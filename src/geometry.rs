//! Pure extrusion geometry: turn each face of a sleeve box into one slab
//! per skin texel, pushed out along the face normal.
//!
//! This module has no mod-API dependency so it can be unit-tested with a
//! plain `rustc --test`. The hook in `lib.rs` feeds it the baked sleeve
//! part's polygons and turns the result back into model polygons.
//!
//! The mod cannot read the skin's pixels through the mod API (it only gets
//! the arm sprite's name), so every texel gets a slab, painted or not.
//! Transparent texels rely on the entity cutout render type discarding
//! their faces, the same way the flat sleeve's transparent texels vanish.

/// One quad: four corners (position in model texels, uv in 0..=1 skin
/// space) and the outward normal. Corner order matches the mod API's
/// baked polygons: right-top, left-top, left-bottom, right-bottom as seen
/// from the front.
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

/// Count texels along the actual edges. A rotated quad can run along V
/// first, and a mirrored one can run backwards. Leave custom UVs alone.
fn texel_grid(face: &Face) -> Option<(usize, usize)> {
    let uv = face.corners.map(|(_, uv)| uv.map(|v| v * 64.0));
    if !uv
        .iter()
        .flatten()
        .all(|v| (0.0..=64.0).contains(v) && v.fract() == 0.0)
    {
        return None;
    }
    let [a, b, c, d] = uv;
    let u = usize::from(a[0] == b[0]);
    let v = 1 - u;
    if a[v] != b[v] || b[u] != c[u] || c[v] != d[v] || d[u] != a[u] {
        return None;
    }
    let cols = (a[u] - b[u]).abs() as usize;
    let rows = (c[v] - b[v]).abs() as usize;
    (cols > 0 && rows > 0).then_some((cols, rows))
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

/// Extrude every face: for each texel, the outer quad at `depth` plus the
/// four side quads joining it to the face. Faces whose uv is not a texel
/// grid are kept flat, unchanged.
pub fn extrude(faces: &[Face], depth: f32) -> Vec<Face> {
    if !depth.is_finite() || depth <= 0.0 {
        return faces.to_vec();
    }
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
        let outward = normal.map(|v| v * winding.signum());
        out.reserve(cols * rows * 5);
        for row in 0..rows {
            for col in 0..cols {
                // Cell corners: right-top, left-top, left-bottom, right-bottom.
                let cell = [
                    at(face, cols, rows, col + 1, row),
                    at(face, cols, rows, col, row),
                    at(face, cols, rows, col, row + 1),
                    at(face, cols, rows, col + 1, row + 1),
                ];
                let outer: [([f32; 3], [f32; 2]); 4] =
                    cell.map(|(pos, uv)| (pushed(pos, normal, depth), uv));
                out.push(Face {
                    corners: outer,
                    normal,
                });
                // A boundary UV can sample the neighbouring pixel, filling
                // transparent holes or punching holes in painted walls.
                let uv = lerp2(cell[0].1, cell[2].1, 0.5);
                for edge in 0..4 {
                    let next = (edge + 1) % 4;
                    let a = cell[edge].0;
                    let b = cell[next].0;
                    let Some(side) = unit(cross(difference(b, a), outward)) else {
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
}
