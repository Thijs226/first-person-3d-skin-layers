use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use horizon_client::hud::HudBatch;
use horizon_client::mobs::{MobType, Part, Polygon};
use horizon_client::options_ui::Page;
use horizon_client::text::Text;
use mod_first_person_3d_skin_layers as fp3d;
use mod_first_person_3d_skin_layers::geometry::{self, Face, SKIN_SIZE};

const CACHE_CAP: usize = 128;

type PlayerKey = (u64, u64, String, bool, u32);
type ArmKey = (u64, u64, String, bool, bool, bool, u32);

static PLAYER_CACHE: LazyLock<Mutex<HashMap<PlayerKey, Option<Arc<Part>>>>> =
    LazyLock::new(Default::default);
static ARM_CACHE: LazyLock<Mutex<HashMap<ArmKey, Arc<Part>>>> = LazyLock::new(Default::default);

/// Lazily loads this mod's persisted settings on first run.
fn ensure_loaded(game: &super::Game<'_>) {
    if fp3d::is_initialized() {
        return;
    }
    let enabled = fp3d::parse_bool_setting(
        game.setting(fp3d::MOD_ID, "enabled").as_deref(),
        true,
    );
    let first_person = fp3d::parse_bool_setting(
        game.setting(fp3d::MOD_ID, "first_person").as_deref(),
        true,
    );
    let depth = fp3d::parse_depth_choice(game.setting(fp3d::MOD_ID, "depth").as_deref());
    fp3d::init_settings(enabled, first_person, depth);
}

/// Returns decoded 64x64 RGBA8 skin pixels for `skin`:
/// 1. Fast path: downloaded multiplayer skins and launcher offline skins in `skin_downloads`.
/// 2. Fallback: vanilla default skins (`entity/player/{wide,slim}/*`) and resource-pack skins
///    extracted once from `gui.atlas` and remembered in `skin_downloads`.
fn skin_pixels(game: &super::Game<'_>, skin: &str) -> Option<Vec<u8>> {
    if let Some(img) = game.skin_downloads.borrow().image(skin) {
        if img.len() >= SKIN_SIZE * SKIN_SIZE * 4 {
            return Some(img.to_vec());
        }
    }
    let rect = *game.gui.atlas.sprites.get(skin)?;
    let aw = game.gui.atlas.width as usize;
    let ah = game.gui.atlas.height as usize;
    if aw == 0 || ah == 0 {
        return None;
    }
    let atlas_pixels = game.gui.atlas.pixels();
    if atlas_pixels.len() < aw * ah * 4 {
        return None;
    }
    let x0 = rect.u0 * aw as f32;
    let y0 = rect.v0 * ah as f32;
    let rw = (rect.u1 - rect.u0) * aw as f32;
    let rh = (rect.v1 - rect.v0) * ah as f32;
    if !x0.is_finite() || !y0.is_finite() || rw <= 0.0 || rh <= 0.0 {
        return None;
    }
    let mut out = vec![0u8; SKIN_SIZE * SKIN_SIZE * 4];
    for py in 0..SKIN_SIZE {
        let sy = (y0 + (py as f32 + 0.5) * rh / SKIN_SIZE as f32)
            .floor()
            .clamp(0.0, (ah - 1) as f32) as usize;
        for px in 0..SKIN_SIZE {
            let sx = (x0 + (px as f32 + 0.5) * rw / SKIN_SIZE as f32)
                .floor()
                .clamp(0.0, (aw - 1) as f32) as usize;
            let src = (sy * aw + sx) * 4;
            let dst = (py * SKIN_SIZE + px) * 4;
            out[dst..dst + 4].copy_from_slice(&atlas_pixels[src..src + 4]);
        }
    }
    game.skin_downloads
        .borrow_mut()
        .remember_image(skin, &out);
    Some(out)
}

fn polygons_to_faces(polygons: &[Polygon]) -> Vec<Face> {
    polygons
        .iter()
        .map(|p| Face {
            corners: p.vertices.map(|v| ([v[0], v[1], v[2]], [v[3], v[4]])),
            normal: p.normal,
        })
        .collect()
}

fn faces_to_polygons(faces: Vec<Face>) -> Vec<Polygon> {
    faces
        .into_iter()
        .map(|f| Polygon {
            normal: f.normal,
            vertices: f
                .corners
                .map(|(pos, uv)| [pos[0], pos[1], pos[2], uv[0], uv[1]]),
            cull_back: false,
        })
        .collect()
}

fn extrude_player_tree(part: &mut Part, rgba: Option<&[u8]>, depth_scale: f32) -> bool {
    let mut changed = false;
    if let Some(ext) = geometry::part_extrusion(&part.name, depth_scale, false) {
        let faces = polygons_to_faces(&part.polygons);
        part.polygons = faces_to_polygons(geometry::extrude_painted_with_inset(
            &faces,
            rgba,
            ext.outward,
            ext.inward,
        ));
        changed = true;
    }
    for child in &mut part.children {
        changed |= extrude_player_tree(child, rgba, depth_scale);
    }
    changed
}

fn extrude_arm_tree(
    part: &mut Part,
    left: bool,
    show_sleeve: bool,
    rgba: Option<&[u8]>,
    depth_scale: f32,
) {
    if geometry::is_arm_sleeve(&part.name, left) {
        if !show_sleeve {
            part.polygons.clear();
        } else if let Some(ext) = geometry::part_extrusion(&part.name, depth_scale, true) {
            let faces = polygons_to_faces(&part.polygons);
            part.polygons = faces_to_polygons(geometry::extrude_painted_with_inset(
                &faces,
                rgba,
                ext.outward,
                ext.inward,
            ));
        }
    }
    for child in &mut part.children {
        extrude_arm_tree(child, left, show_sleeve, rgba, depth_scale);
    }
}

/// Independent third-person / F5 / inventory-preview 3D skin layers builder.
/// Replaces Horizon's built-in `skin_3d_model_body` so this mod controls 3D
/// skin layers independently of `threeDSkinLayers`.
pub fn skin_3d_model(
    game: &super::Game<'_>,
    kind: &Arc<MobType>,
    skin: &str,
    slim: bool,
) -> Option<Arc<Part>> {
    ensure_loaded(game);
    if !fp3d::enabled() {
        return None;
    }
    let epoch = fp3d::epoch();
    let atlas_rev = game.gui.atlas.revision;
    let choice = fp3d::depth_choice();
    let key = (epoch, atlas_rev, skin.to_owned(), slim, choice);
    if let Ok(cache) = PLAYER_CACHE.lock()
        && let Some(cached) = cache.get(&key)
    {
        return cached.clone();
    }

    let rgba = skin_pixels(game, skin)?;
    let model_key = if slim { "player_slim#main" } else { "main" };
    let mut part: Part = kind
        .layer(model_key)
        .map(|p| (**p).clone())
        .unwrap_or_else(|| (*kind.model).clone());
    let depth = geometry::depth_of(choice);
    let built = extrude_player_tree(&mut part, Some(&rgba), depth).then(|| Arc::new(part));

    if let Ok(mut cache) = PLAYER_CACHE.lock() {
        if cache.len() >= CACHE_CAP {
            cache.clear();
        }
        cache.insert(key, built.clone());
    }
    built
}

/// Refresh cached `skin_3d` on live world players and the local player model
/// immediately when a Skin Customization setting is toggled.
fn refresh_live_players(game: &mut super::Game<'_>) {
    if let Ok(mut cache) = PLAYER_CACHE.lock() {
        cache.clear();
    }
    if let Ok(mut cache) = ARM_CACHE.lock() {
        cache.clear();
    }
    let local_update = game.player_model.as_ref().and_then(|m| {
        let skin = m.skin.clone()?;
        let kind = m.kind.clone();
        let slim = m.slim;
        Some(skin_3d_model(game, &kind, &skin, slim))
    });
    if let Some(skin_3d) = local_update
        && let Some(mob) = game.player_model.as_mut()
    {
        mob.skin_3d = skin_3d;
    }
    let remote_updates: Vec<(usize, Option<Arc<Part>>)> = game
        .mobs
        .iter()
        .enumerate()
        .filter(|(_, m)| &*m.kind.id == "minecraft:player")
        .filter_map(|(i, m)| {
            let skin = m.skin.as_deref()?;
            Some((i, skin_3d_model(game, &m.kind, skin, m.slim)))
        })
        .collect();
    for (i, skin_3d) in remote_updates {
        if let Some(mob) = game.mobs.get_mut(i) {
            mob.skin_3d = skin_3d;
        }
    }
}

fn resolve_first_person_arm_skin<'a>(
    game: &'a super::Game<'_>,
) -> Option<(&'a str, horizon_client::hud::Rect, Option<u32>, bool)> {
    let model = game.player_model.as_ref();
    let slim = model.is_some_and(|m| m.slim);
    if let Some(skin) = model.and_then(|m| m.skin.as_deref())
        && let Some((handle, [w, h])) = game.dynamic_textures.lookup(skin)
    {
        return Some((
            skin,
            horizon_client::hud::Rect {
                u0: 0.0,
                v0: 0.0,
                u1: 1.0,
                v1: 1.0,
                w,
                h,
            },
            Some(handle),
            slim,
        ));
    }
    let sprites = &game.gui.atlas.sprites;
    let (sprite, rect) = model
        .and_then(|m| m.skin.as_deref())
        .and_then(|skin| sprites.get_key_value(skin))
        .or_else(|| sprites.get_key_value("entity/player/wide/steve"))?;
    Some((sprite.as_str(), *rect, None, slim))
}

/// First-person arm rendering with 3D extruded sleeve slabs.
/// Active only when BOTH Setting 1 (3D Skin Layers) AND Setting 2 (3D First-Person) are ON.
pub fn first_person_arm(
    game: &super::Game<'_>,
    left: bool,
    m: glam::Mat4,
    light: u32,
    partial: f32,
    out: &mut Vec<crate::game::Vertex>,
) -> ::core::ops::ControlFlow<()> {
    ensure_loaded(game);
    if !fp3d::first_person_enabled() {
        return ::core::ops::ControlFlow::Continue(());
    }

    if mod_api::__private::listened(mod_api::HookId::RenderArm) {
        let eye = game.eye_position().unwrap_or_default();
        let mut draw = crate::game::BlockEntityDraw::posed(
            partial,
            game.world.game_time,
            light,
            eye.map(|c| c.floor() as i32),
            m,
            horizon_client::block_entity_render::diffuse_lights(
                game.dim == crate::game::Dim::Nether,
            ),
            std::mem::take(out),
        )
        .animated(game.animation_time());
        let mut canceled = false;
        game.native_render_arm(
            game.own_uuid(),
            game.own_entity_id(),
            left,
            &mut draw,
            &mut canceled,
        );
        *out = draw.into_vertices();
        if canceled {
            return ::core::ops::ControlFlow::Break(());
        }
    }

    let Some((skin_name, r, dynamic_handle, slim)) = resolve_first_person_arm_skin(game) else {
        return ::core::ops::ControlFlow::Break(());
    };
    let Some(base_arm) = game.res.player_arm(slim, left).as_ref() else {
        return ::core::ops::ControlFlow::Break(());
    };

    let show_sleeve = game.settings.file.bool(if left {
        "modelPart_left_sleeve"
    } else {
        "modelPart_right_sleeve"
    });
    let epoch = fp3d::epoch();
    let atlas_rev = game.gui.atlas.revision;
    let choice = fp3d::depth_choice();
    let key = (
        epoch,
        atlas_rev,
        skin_name.to_owned(),
        slim,
        left,
        show_sleeve,
        choice,
    );

    let arm = if let Ok(cache) = ARM_CACHE.lock()
        && let Some(cached) = cache.get(&key)
    {
        Arc::clone(cached)
    } else {
        let rgba = if dynamic_handle.is_none() {
            skin_pixels(game, skin_name)
        } else {
            None
        };
        let mut cloned = base_arm.clone();
        extrude_arm_tree(
            &mut cloned,
            left,
            show_sleeve,
            rgba.as_deref(),
            geometry::depth_of(choice),
        );
        let built = Arc::new(cloned);
        if let Ok(mut cache) = ARM_CACHE.lock() {
            if cache.len() >= CACHE_CAP {
                cache.clear();
            }
            cache.insert(key, Arc::clone(&built));
        }
        built
    };

    let z_rot = if left { -0.1 } else { 0.1 };
    let pose = |p: &Part| {
        let mut pose = p.pose;
        pose[3] = 0.0;
        pose[4] = 0.0;
        pose[5] = if p.name == arm.name { z_rot } else { 0.0 };
        pose
    };
    let arm_start = out.len();
    horizon_client::mobs::render_model(&arm, m, &pose, [r.u0, r.v0, r.u1, r.v1], light, 0, out);
    if let Some(handle) = dynamic_handle {
        let glint_uv = horizon_client::gfx::encode_dynamic_texture_handle(handle);
        for v in &mut out[arm_start..] {
            v.layer = (v.layer & !0xffff) | horizon_client::gfx::DYNAMIC_OPAQUE_OVERLAY;
            v.glint_uv = glint_uv;
        }
    }
    ::core::ops::ControlFlow::Break(())
}

// --- Options > Skin Customization UI ---

fn tr_or<'a>(key: &str, fallback: &'a str) -> String {
    let text = horizon_client::lang::get(key);
    if text.is_empty() || text == key {
        fallback.to_owned()
    } else {
        text
    }
}

fn on_off_text(on: bool) -> String {
    if on {
        tr_or("options.on", "ON")
    } else {
        tr_or("options.off", "OFF")
    }
}

fn skin_page_rects(w: f32, scroll: f32) -> ([f32; 4], [f32; 4]) {
    let cx = (w / 2.0).floor();
    // Row 3 right column (takes over Opt::SkinLayers3d's slot cleanly, no duplicate).
    let btn_3d = [cx + 5.0, 112.0 - scroll, 150.0, 20.0];
    // Row 4 right column (paired beside Main Hand).
    let btn_fp = [cx + 5.0, 137.0 - scroll, 150.0, 20.0];
    (btn_3d, btn_fp)
}

fn in_rect((mx, my): (f32, f32), [x, y, w, h]: [f32; 4]) -> bool {
    mx >= x && my >= y && mx < x + w && my < y + h
}

fn wrap_tooltip(text: &str, max_chars: usize) -> Vec<Text> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if !current.is_empty() && current.chars().count() + 1 + word.chars().count() > max_chars {
            lines.push(Text::literal(std::mem::take(&mut current)));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        lines.push(Text::literal(current));
    }
    lines
}

/// Draws the two 3D Skin Layers buttons in Options > Skin Customization:
/// 1. `3D Skin Layers: ON/OFF`
/// 2. `3D First-Person: ON/OFF` (greyed out / inactive when 3D Skin Layers is OFF)
pub fn after_draw_options(game: &mut super::Game<'_>, batch: &mut HudBatch) {
    ensure_loaded(game);
    if game.ui.options.page() != Page::Skin || game.ui.options.resource_error.is_some() {
        return;
    }
    let enabled_3d = fp3d::enabled();
    let fp_effective = fp3d::first_person_enabled();
    if game.settings.extras.three_d_skin_layers != enabled_3d {
        game.settings.extras.three_d_skin_layers = enabled_3d;
    }
    let (w, h) = (batch.width, batch.height);
    let top = 33.0;
    let bottom = h - 33.0;
    let scroll = game.ui.options.scroll;
    let cursor = game.cursor.pixel();
    let (btn_3d, btn_fp) = skin_page_rects(w, scroll);

    let label_3d = Text::literal(format!(
        "{}: {}",
        tr_or("first_person_3d_skin_layers.setting.enabled", "3D Skin Layers"),
        on_off_text(enabled_3d),
    ));
    let label_fp = Text::literal(format!(
        "{}: {}",
        tr_or(
            "first_person_3d_skin_layers.setting.first_person",
            "3D First-Person",
        ),
        on_off_text(fp_effective),
    ));

    let mut clipped = false;
    let mut tooltip_text: Option<String> = None;

    for (rect, label, active, tip_key, tip_fallback) in [
        (
            btn_3d,
            label_3d,
            true,
            "first_person_3d_skin_layers.setting.enabled.tooltip",
            "Extrude outer skin layers (hat, jacket, sleeves, pants) into 3D pixel slabs.",
        ),
        (
            btn_fp,
            label_fp,
            enabled_3d,
            "first_person_3d_skin_layers.setting.first_person.tooltip",
            "Show 3D skin layers on your arm in first person. Requires 3D Skin Layers to be ON.",
        ),
    ] {
        let [x, y, bw, bh] = rect;
        if y + bh <= top || y >= bottom {
            continue;
        }
        let pointer_in_list = cursor.1 >= top && cursor.1 < bottom;
        let hovered = pointer_in_list && in_rect(cursor, rect);
        let start = batch.vertices.len();
        horizon_client::ui::button(
            batch,
            &game.gui.atlas,
            x,
            y,
            bw,
            bh,
            &label,
            active,
            active && hovered,
        );
        if y < top || y + bh > bottom {
            batch.clip_since(start, 0.0, top, w, bottom);
            clipped = true;
        }
        if hovered {
            tooltip_text = Some(tr_or(tip_key, tip_fallback));
        }
    }

    if clipped {
        horizon_client::ui::separators(
            batch,
            &game.gui.atlas,
            top,
            bottom,
            game.player.is_some(),
        );
    }

    if let Some(tip) = tooltip_text {
        let lines = wrap_tooltip(&tip, 34);
        horizon_client::ui::tooltip(batch, &game.gui.atlas, &lines, cursor);
    }
}

/// Handles clicks on the two 3D Skin Layers buttons in Options > Skin Customization.
pub fn on_options_mouse(
    game: &mut super::Game<'_>,
    pressed: bool,
    right: bool,
) -> ::core::ops::ControlFlow<horizon_client::Result<()>> {
    ensure_loaded(game);
    if !pressed
        || right
        || game.ui.options.page() != Page::Skin
        || game.ui.options.resource_error.is_some()
    {
        return ::core::ops::ControlFlow::Continue(());
    }
    let (w, h) = game.gui_size();
    let top = 33.0;
    let bottom = h - 33.0;
    let cursor = game.cursor.input();
    if cursor.1 < top || cursor.1 >= bottom {
        return ::core::ops::ControlFlow::Continue(());
    }
    let (btn_3d, btn_fp) = skin_page_rects(w, game.ui.options.scroll);

    if in_rect(cursor, btn_3d) {
        let next = !fp3d::enabled();
        fp3d::set_enabled(next);
        game.set_setting(
            fp3d::MOD_ID,
            "enabled",
            if next { "true" } else { "false" },
        );
        game.settings.extras.three_d_skin_layers = next;
        game.settings.save(&super::Game::options_path());
        refresh_live_players(game);
        game.audio.play_button_click();
        game.ui_wait.clicked();
        return ::core::ops::ControlFlow::Break(Ok(()));
    }

    if in_rect(cursor, btn_fp) {
        if fp3d::enabled() {
            let next = !fp3d::raw_first_person();
            fp3d::set_first_person(next);
            game.set_setting(
                fp3d::MOD_ID,
                "first_person",
                if next { "true" } else { "false" },
            );
            game.audio.play_button_click();
            game.ui_wait.clicked();
        }
        return ::core::ops::ControlFlow::Break(Ok(()));
    }

    ::core::ops::ControlFlow::Continue(())
}
