//! Pure extrusion geometry: turn each face of a player outer-layer box into
//! one 3D slab per painted skin texel, pushed out along the face normal.
//!
//! This module has no mod-API or engine dependency so it can be unit-tested
//! with a plain `rustc --edition 2024 --test src/geometry.rs`.

/// Standard Minecraft player skin edge size in texels.
pub const SKIN_SIZE: usize = 64;

/// Texels with alpha at or below this threshold are treated as transparent and
/// skipped when pixel data is available (matching 3D Skin Layers' cutoff).
pub const ALPHA_CUTOFF: u8 = 8;

/// All outer skin layer parts in `PlayerModel`, including split-limb bend
/// overlays (forearms/elbows, shins/knees, chest/waist).
pub const OUTER_PARTS: [&str; 16] = [
    "hat",
    "jacket",
    "chest_jacket",
    "waist_jacket",
    "right_sleeve",
    "right_forearm_sleeve",
    "right_elbow_sleeve",
    "left_sleeve",
    "left_forearm_sleeve",
    "left_elbow_sleeve",
    "right_pants",
    "right_shin_pants",
    "right_knee_pants",
    "left_pants",
    "left_shin_pants",
    "left_knee_pants",
];

/// Whether `name` is an outer skin layer part on a player model.
pub fn is_outer_part(name: &str) -> bool {
    OUTER_PARTS.contains(&name)
}

/// Whether `name` is an outer sleeve part belonging to the `left` or right arm.
pub fn is_arm_sleeve(name: &str, left: bool) -> bool {
    if left {
        matches!(
            name,
            "left_sleeve" | "left_forearm_sleeve" | "left_elbow_sleeve"
        )
    } else {
        matches!(
            name,
            "right_sleeve" | "right_forearm_sleeve" | "right_elbow_sleeve"
        )
    }
}

/// One quad: four corners (position in model texels, uv in 0..=1 skin
/// space) and the outward normal. Corner order matches Horizon's baked
/// polygons: right-top, left-top, left-bottom, right-bottom as seen from the
/// front.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub corners: [([f32; 3], [f32; 2]); 4],
    pub normal: [f32; 3],
}

/// Depths the settings offer, in model texels (1 = one skin texel, the
/// depth the 3D Skin Layers mod uses by default).
pub const DEPTHS: [f32; 4] = [0.5, 1.0, 1.5, 2.0];

/// The depth for a settings choice index; out-of-range reads as 1.0.
pub fn depth_of(choice: u32) -> f32 {
    DEPTHS.get(choice as usize).copied().unwrap_or(1.0)
}

/// Extrusion offsets relative to a vanilla outer-layer quad:
/// - `outward`: distance pushed outward along the face normal beyond the vanilla outer quad.
/// - `inward`: distance the slab side walls extend inward along `-normal` back to the inner
///   body surface (`0.50` for `hat`, `0.25` for body/limb outer parts) so slabs sit flush on
///   the skin rather than floating.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartExtrusion {
    pub outward: f32,
    pub inward: f32,
}

/// Returns armor-safe extrusion offsets for `part_name` at `depth_scale` (`DEPTHS`: 0.5..=2.0).
///
/// Vanilla outer quads start at `+0.50` (`hat`) or `+0.25` (`jacket`, sleeves, pants), while
/// worn armor sits at `+0.40` (leggings legs), `+0.50` (leggings waist), `+0.75` (worn skulls),
/// `+0.90` (boots), and `+1.00` (helmet, chestplate). Clamping `outward` per part keeps every
/// third-person slab strictly inside worn armor at all depth settings while anchoring walls
/// flush to the inner body (`0.00`).
pub fn part_extrusion(
    part_name: &str,
    depth_scale: f32,
    first_person: bool,
) -> Option<PartExtrusion> {
    if !is_outer_part(part_name) {
        return None;
    }
    let scale = if depth_scale.is_finite() && depth_scale > 0.0 {
        depth_scale
    } else {
        1.0
    };
    if first_person {
        // No armor is rendered on the first-person arm.
        return Some(PartExtrusion {
            outward: (0.25 * scale).min(0.65),
            inward: 0.25,
        });
    }
    let ext = match part_name {
        // Head: hat is +0.50; skulls are +0.75 (max +0.25), helmets are +1.00 (max +0.50).
        // Total thickness from head skin: 0.68 at 1.0x (max 0.72, matching tr7zw's 4 * 1.18).
        "hat" => PartExtrusion {
            outward: (0.18 * scale).min(0.22),
            inward: 0.50,
        },
        // Arms: sleeve is +0.25; chestplate pauldrons are +1.00 (max +0.75).
        // Total thickness from arm skin: 0.45 at 1.0x (max 0.75).
        "left_sleeve"
        | "left_forearm_sleeve"
        | "left_elbow_sleeve"
        | "right_sleeve"
        | "right_forearm_sleeve"
        | "right_elbow_sleeve" => PartExtrusion {
            outward: (0.20 * scale).min(0.50),
            inward: 0.25,
        },
        // Torso: jacket is +0.25; leggings belt is +0.50 (max +0.25), chestplate is +1.00.
        // Total thickness from torso skin: 0.37 at 1.0x (max 0.43).
        "jacket" | "chest_jacket" | "waist_jacket" => PartExtrusion {
            outward: (0.12 * scale).min(0.18),
            inward: 0.25,
        },
        // Legs: pants are +0.25; leggings are +0.40 (max +0.15), boots are +0.90.
        // Total thickness from leg skin: 0.33 at 1.0x (max 0.35).
        "left_pants"
        | "left_shin_pants"
        | "left_knee_pants"
        | "right_pants"
        | "right_shin_pants"
        | "right_knee_pants" => PartExtrusion {
            outward: (0.08 * scale).min(0.10),
            inward: 0.25,
        },
        _ => return None,
    };
    Some(ext)
}

/// Count texels along the actual edges. A rotated quad can run along V
/// first, and a mirrored one can run backwards. Leave custom UVs alone.
fn texel_grid(face: &Face) -> Option<(usize, usize)> {
    let size = SKIN_SIZE as f32;
    let uv = face.corners.map(|(_, uv)| uv.map(|v| v * size));
    if !uv
        .iter()
        .flatten()
        .all(|v| (0.0..=size).contains(v) && (*v - v.round()).abs() < 1e-3)
    {
        return None;
    }
    let [a, b, c, d] = uv.map(|p| p.map(f32::round));
    let u = usize::from(a[0] == b[0]);
    let v = 1 - u;
    if a[v] != b[v] || b[u] != c[u] || c[v] != d[v] || d[u] != a[u] {
        return None;
    }
    let cols = (a[u] - b[u]).abs() as usize;
    let rows = (c[v] - b[v]).abs() as usize;
    (cols > 0 && rows > 0 && cols <= 32 && rows <= 32).then_some((cols, rows))
}

fn difference(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(n: [f32; 3]) -> Option<[f32; 3]> {
    let len = dot(n, n).sqrt();
    (len.is_finite() && len > 0.0).then(|| n.map(|v| v / len))
}

fn lerp(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn lerp2(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// Point at grid position (col, row) of `cols`x`rows`, bilinear over the
/// face. Corners: 0 right-top, 1 left-top, 2 left-bottom, 3 right-bottom.
fn at(face: &Face, cols: usize, rows: usize, col: usize, row: usize) -> ([f32; 3], [f32; 2]) {
    let fx = col as f32 / cols as f32; // 0 at left edge, 1 at right
    let fy = row as f32 / rows as f32; // 0 at top edge, 1 at bottom
    let top_pos = lerp(face.corners[1].0, face.corners[0].0, fx);
    let bot_pos = lerp(face.corners[2].0, face.corners[3].0, fx);
    let top_uv = lerp2(face.corners[1].1, face.corners[0].1, fx);
    let bot_uv = lerp2(face.corners[2].1, face.corners[3].1, fx);
    (lerp(top_pos, bot_pos, fy), lerp2(top_uv, bot_uv, fy))
}

fn pushed(p: [f32; 3], normal: [f32; 3], depth: f32) -> [f32; 3] {
    [
        p[0] + normal[0] * depth,
        p[1] + normal[1] * depth,
        p[2] + normal[2] * depth,
    ]
}

/// Extrude every face into 3D slabs without skin pixel filtering (fallback when
/// decoded RGBA pixels are unavailable).
pub fn extrude(faces: &[Face], depth: f32) -> Vec<Face> {
    extrude_painted(faces, None, depth)
}

/// Extrude every face using optional 64x64 RGBA8 skin pixels.
///
/// When `skin_rgba` contains at least `64 * 64 * 4` bytes:
/// - Transparent texels (`alpha <= ALPHA_CUTOFF`) emit no faces.
/// - Internal walls shared between two adjacent painted texels are omitted.
///
/// When `skin_rgba` is `None` (or too short), every grid texel gets an outer
/// cap and four walls. Non-grid or degenerate faces are left flat, unchanged.
pub fn extrude_painted(faces: &[Face], skin_rgba: Option<&[u8]>, depth: f32) -> Vec<Face> {
    if !depth.is_finite() || depth <= 0.0 {
        return faces.to_vec();
    }
    extrude_painted_with_inset(faces, skin_rgba, depth, 0.0)
}

/// Extrude every face with outer caps pushed out by `outward` along the face
/// normal and side walls anchored `inward` behind the source quad (flush to the
/// inner body surface).
pub fn extrude_painted_with_inset(
    faces: &[Face],
    skin_rgba: Option<&[u8]>,
    outward: f32,
    inward: f32,
) -> Vec<Face> {
    let inset = if inward.is_finite() && inward > 0.0 {
        inward
    } else {
        0.0
    };
    if !outward.is_finite() || outward < 0.0 || outward + inset <= 0.0 {
        return faces.to_vec();
    }
    let skin = skin_rgba.filter(|buf| buf.len() >= SKIN_SIZE * SKIN_SIZE * 4);
    let mut out = Vec::new();
    for face in faces {
        let (Some((cols, rows)), Some(normal)) = (texel_grid(face), unit(face.normal)) else {
            out.push(*face);
            continue;
        };
        let positions = face.corners.map(|(pos, _)| pos);
        if !positions.iter().flatten().all(|v| v.is_finite()) {
            out.push(*face);
            continue;
        }
        let [a, b, c, _] = positions;
        let winding = dot(cross(difference(b, a), difference(c, b)), normal);
        if !winding.is_finite() || winding == 0.0 {
            out.push(*face);
            continue;
        }
        let outward_n = normal.map(|v| v * winding.signum());
        let is_painted = |col: isize, row: isize| -> bool {
            if col < 0 || row < 0 || col >= cols as isize || row >= rows as isize {
                return false;
            }
            let Some(rgba) = skin else {
                return true;
            };
            let (col, row) = (col as usize, row as usize);
            let rt = at(face, cols, rows, col + 1, row).1;
            let lb = at(face, cols, rows, col, row + 1).1;
            let center = lerp2(rt, lb, 0.5);
            let max_idx = (SKIN_SIZE - 1) as f32;
            let px = (center[0] * SKIN_SIZE as f32).floor().clamp(0.0, max_idx) as usize;
            let py = (center[1] * SKIN_SIZE as f32).floor().clamp(0.0, max_idx) as usize;
            rgba[(py * SKIN_SIZE + px) * 4 + 3] > ALPHA_CUTOFF
        };
        out.reserve(cols * rows * if skin.is_some() { 2 } else { 5 });
        // Neighbor grid offsets corresponding to cell edges 0..4:
        // 0: top (0->1), 1: left (1->2), 2: bottom (2->3), 3: right (3->0).
        const NEIGHBORS: [(isize, isize); 4] = [(0, -1), (-1, 0), (0, 1), (1, 0)];
        for row in 0..rows {
            for col in 0..cols {
                if !is_painted(col as isize, row as isize) {
                    continue;
                }
                // Cell corners: right-top, left-top, left-bottom, right-bottom.
                let cell = [
                    at(face, cols, rows, col + 1, row),
                    at(face, cols, rows, col, row),
                    at(face, cols, rows, col, row + 1),
                    at(face, cols, rows, col + 1, row + 1),
                ];
                let outer: [([f32; 3], [f32; 2]); 4] =
                    cell.map(|(pos, uv)| (pushed(pos, normal, outward), uv));
                out.push(Face {
                    corners: outer,
                    normal,
                });
                // A boundary UV can sample the neighbouring pixel, filling
                // transparent holes or punching holes in painted walls.
                let uv = lerp2(cell[0].1, cell[2].1, 0.5);
                for (edge, (dc, dr)) in NEIGHBORS.iter().enumerate() {
                    if skin.is_some() && is_painted(col as isize + dc, row as isize + dr) {
                        continue;
                    }
                    let next = (edge + 1) % 4;
                    let a = pushed(cell[edge].0, normal, -inset);
                    let b = pushed(cell[next].0, normal, -inset);
                    let Some(side) = unit(cross(difference(b, a), outward_n)) else {
                        continue;
                    };
                    out.push(Face {
                        corners: [(outer[next].0, uv), (outer[edge].0, uv), (a, uv), (b, uv)],
                        normal: side,
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sleeve front face: 4 wide, 12 tall, at z = -2.25 (inflated),
    /// uv of the right sleeve's north face on a 64x64 skin.
    fn front() -> Face {
        let (u0, v0) = (44.0 / 64.0, 36.0 / 64.0);
        let (u1, v1) = (48.0 / 64.0, 48.0 / 64.0);
        Face {
            corners: [
                ([2.25, -2.25, -2.25], [u1, v0]),
                ([-2.25, -2.25, -2.25], [u0, v0]),
                ([-2.25, 9.75, -2.25], [u0, v1]),
                ([2.25, 9.75, -2.25], [u1, v1]),
            ],
            normal: [0.0, 0.0, -1.0],
        }
    }

    fn blank_skin() -> Vec<u8> {
        vec![0u8; SKIN_SIZE * SKIN_SIZE * 4]
    }

    fn paint(skin: &mut [u8], x: usize, y: usize, alpha: u8) {
        let i = (y * SKIN_SIZE + x) * 4;
        skin[i] = 200;
        skin[i + 1] = 100;
        skin[i + 2] = 50;
        skin[i + 3] = alpha;
    }

    #[test]
    fn one_slab_per_texel() {
        let out = extrude(&[front()], 1.0);
        // 4x12 texels, outer + 4 sides each.
        assert_eq!(out.len(), 4 * 12 * 5);
    }

    #[test]
    fn outer_face_pushed_by_depth() {
        let out = extrude(&[front()], 1.5);
        let outer = out[0];
        assert_eq!(outer.normal, [0.0, 0.0, -1.0]);
        for (pos, _) in outer.corners {
            assert_eq!(pos[2], -2.25 - 1.5);
        }
        // First texel is top-left: x from -2.25 to -1.125 (4.5 wide / 4).
        let xs: Vec<f32> = outer.corners.iter().map(|c| c.0[0]).collect();
        assert_eq!(xs.iter().cloned().fold(f32::MAX, f32::min), -2.25);
        assert_eq!(xs.iter().cloned().fold(f32::MIN, f32::max), -1.125);
    }

    #[test]
    fn depth_choices() {
        assert_eq!(depth_of(0), 0.5);
        assert_eq!(depth_of(1), 1.0);
        assert_eq!(depth_of(3), 2.0);
        assert_eq!(depth_of(99), 1.0);
    }

    #[test]
    fn non_grid_face_kept_flat() {
        let mut f = front();
        f.corners[0].1 = [0.001, 0.0];
        f.corners[1].1 = [0.0, 0.0];
        f.corners[2].1 = [0.0, 0.001];
        f.corners[3].1 = [0.001, 0.001];
        assert_eq!(extrude(&[f], 1.0), vec![f]);
    }

    #[test]
    fn slab_walls_only_sample_their_own_texel() {
        for slab in extrude(&[front()], 1.0).chunks_exact(5) {
            let outer = &slab[0].corners;
            let center = lerp2(outer[0].1, outer[2].1, 0.5);
            for wall in &slab[1..] {
                assert!(wall.corners.iter().all(|&(_, uv)| uv == center));
            }
        }
    }

    #[test]
    fn slim_and_rotated_faces_keep_one_pixel_per_cell() {
        let mut f = front();
        f.corners[0].1[0] = 47.0 / 64.0;
        f.corners[3].1[0] = 47.0 / 64.0;
        for _ in 0..4 {
            let out = extrude(&[f], 0.5);
            assert_eq!(out.len(), 3 * 12 * 5);
            for cap in out.iter().step_by(5) {
                let a = cap.corners[0].1;
                let b = cap.corners[2].1;
                assert_eq!((a[0] - b[0]).abs(), 1.0 / 64.0);
                assert_eq!((a[1] - b[1]).abs(), 1.0 / 64.0);
            }
            f.corners.rotate_left(1);
        }
    }

    #[test]
    fn walls_face_out_for_either_winding() {
        let mut f = front();
        for _ in 0..2 {
            let out = extrude(&[f], 1.0);
            let center = lerp(out[0].corners[0].0, out[0].corners[2].0, 0.5);
            for wall in &out[1..5] {
                let (p, n) = (wall.corners[0].0, wall.normal);
                let outward = (0..3).map(|i| (p[i] - center[i]) * n[i]).sum::<f32>();
                assert!(outward > 0.0);
            }
            f.corners.reverse();
        }
    }

    #[test]
    fn invalid_corner_does_not_spread_across_the_sleeve() {
        let mut f = front();
        f.corners[3].0[1] = f32::INFINITY;
        assert_eq!(extrude(&[f], 1.0), [f]);
    }

    #[test]
    fn invalid_or_fractional_uvs_do_not_expand() {
        let mut skew = front();
        skew.corners[0].1[0] -= 1.0 / 64.0;
        let mut fractional = front();
        for corner in &mut fractional.corners {
            corner.1[1] -= 0.4 / 64.0;
        }
        let mut flat = front();
        flat.normal = [0.0; 3];
        let faces = [skew, fractional, flat];
        assert_eq!(extrude(&faces, 1.0).len(), faces.len());
        assert_eq!(extrude(&[front()], 0.0), [front()]);
    }

    #[test]
    fn transparent_face_emits_no_slabs() {
        let skin = blank_skin();
        assert!(extrude_painted(&[front()], Some(&skin), 1.0).is_empty());
    }

    #[test]
    fn single_painted_texel_emits_cap_and_four_walls() {
        let mut skin = blank_skin();
        paint(&mut skin, 44, 36, 255);
        // Alpha at cutoff stays transparent.
        paint(&mut skin, 45, 36, ALPHA_CUTOFF);
        let out = extrude_painted(&[front()], Some(&skin), 1.0);
        assert_eq!(out.len(), 5);
    }

    #[test]
    fn adjacent_painted_texels_omit_shared_internal_wall() {
        let mut skin = blank_skin();
        paint(&mut skin, 44, 36, 255);
        paint(&mut skin, 45, 36, 255);
        // Two caps + 6 outer perimeter walls (2 shared internal walls omitted).
        let out = extrude_painted(&[front()], Some(&skin), 1.0);
        assert_eq!(out.len(), 8);
    }

    #[test]
    fn painted_extrusion_handles_rotated_and_mirrored_faces() {
        let mut skin = blank_skin();
        paint(&mut skin, 44, 36, 255);
        paint(&mut skin, 44, 37, 255);
        let mut f = front();
        for _ in 0..4 {
            assert_eq!(extrude_painted(&[f], Some(&skin), 1.0).len(), 8);
            f.corners.rotate_left(1);
        }
        f.corners.reverse();
        assert_eq!(extrude_painted(&[f], Some(&skin), 1.0).len(), 8);
    }

    #[test]
    fn outer_part_and_arm_sleeve_matchers() {
        assert!(is_outer_part("hat"));
        assert!(is_outer_part("jacket"));
        assert!(is_outer_part("left_sleeve"));
        assert!(is_outer_part("right_forearm_sleeve"));
        assert!(is_outer_part("left_knee_pants"));
        assert!(!is_outer_part("head"));
        assert!(!is_outer_part("right_arm"));

        assert!(is_arm_sleeve("left_sleeve", true));
        assert!(is_arm_sleeve("left_elbow_sleeve", true));
        assert!(!is_arm_sleeve("right_sleeve", true));
        assert!(is_arm_sleeve("right_sleeve", false));
        assert!(is_arm_sleeve("right_forearm_sleeve", false));
        assert!(!is_arm_sleeve("left_sleeve", false));
    }

    #[test]
    fn inset_anchors_side_walls_flush_to_inner_body_and_winds_outward() {
        let mut skin = blank_skin();
        paint(&mut skin, 44, 36, 255);
        let out = extrude_painted_with_inset(&[front()], Some(&skin), 0.20, 0.25);
        assert_eq!(out.len(), 5);
        let cap = out[0];
        for (pos, _) in cap.corners {
            assert!((pos[2] - (-2.45)).abs() < 1e-5, "cap z={}", pos[2]);
        }
        let center = lerp(cap.corners[0].0, cap.corners[2].0, 0.5);
        for wall in &out[1..5] {
            // Outer edge sits at -2.45 and inner edge reaches -2.00 (flush with inner arm).
            assert!((wall.corners[0].0[2] - (-2.45)).abs() < 1e-5);
            assert!((wall.corners[1].0[2] - (-2.45)).abs() < 1e-5);
            assert!((wall.corners[2].0[2] - (-2.00)).abs() < 1e-5);
            assert!((wall.corners[3].0[2] - (-2.00)).abs() < 1e-5);
            let (p, n) = (wall.corners[0].0, wall.normal);
            let outward = (0..3).map(|i| (p[i] - center[i]) * n[i]).sum::<f32>();
            assert!(outward > 0.0);
        }
    }

    #[test]
    fn third_person_parts_stay_strictly_inside_armor_at_all_depths() {
        for part in OUTER_PARTS {
            for &scale in &DEPTHS {
                let ext = part_extrusion(part, scale, false).expect(part);
                let total = ext.inward + ext.outward;
                if part == "hat" {
                    assert!(total < 0.75, "{part} at {scale} exceeds skull envelope: {total}");
                    assert!(total < 1.00, "{part} at {scale} exceeds helmet envelope: {total}");
                } else if part.contains("sleeve") {
                    assert!(
                        total < 1.00,
                        "{part} at {scale} exceeds chestplate envelope: {total}"
                    );
                } else if part.contains("jacket") {
                    assert!(
                        total < 0.50,
                        "{part} at {scale} exceeds leggings waist envelope: {total}"
                    );
                } else if part.contains("pants") {
                    assert!(
                        total < 0.40,
                        "{part} at {scale} exceeds leggings leg envelope: {total}"
                    );
                }
            }
        }
        assert!(part_extrusion("head", 1.0, false).is_none());
        assert!(part_extrusion("right_arm", 1.0, true).is_none());
    }
}
