//! First-Person 3D Skin Layers: extrudes the first-person arm's sleeve
//! texels into slabs, matching Horizon's built-in third-person 3D skin
//! layers (`threeDSkinLayers`) in first person.
//!
//! How: the `render_arm` hook fires before the first-person arm is drawn
//! (empty main hand and the arms under a held map, every case where
//! vanilla draws the arm), with the draw pose at the arm model's origin.
//! The mod bakes the vanilla player layer, replaces the sleeve part's flat
//! polygons with per-texel slabs (see `geometry`), draws the arm itself
//! with the local player's skin sprite, and cancels vanilla's flat arm.
//!
//! Known limits, honestly:
//! - The mod API gives the arm sprite's name, not the skin's pixels, so
//!   every texel gets a slab; transparent texels rely on the entity
//!   cutout render type discarding their faces.
//! - This only covers first person. Third person is the built-in
//!   `threeDSkinLayers` option; enable both for the full effect. The mod
//!   cannot read that option, so it has its own toggle and depth setting
//!   (Options > Mods), mirroring `threeDSkinLayersDepth`'s values.
mod geometry;

use geometry::Face;
use mod_api::{
    ClientHost, Flow, Hooks, ModelBakingCompletedEvent, ModelPart, ModelPolygon, ModelVertex,
    Registrar, RegistrationContext, RenderArmEvent, SettingSpec,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const MOD_ID: &str = "first_person_3d_skin_layers";

type ArmKey = (bool, bool, u32);
type CachedArm = Option<Arc<ModelPart>>;

#[derive(Default)]
struct Mod {
    /// Baked, extruded arms by (slim, left, depth choice). Baked once;
    /// the player layer is read from resources on each bake, so never
    /// bake per frame.
    arms: Mutex<HashMap<ArmKey, CachedArm>>,
}

impl Mod {
    fn arm(&self, host: &dyn ClientHost, slim: bool, left: bool, choice: u32) -> CachedArm {
        let choice = if (choice as usize) < geometry::DEPTHS.len() {
            choice
        } else {
            1
        };
        let key = (slim, left, choice);
        if let Some(arm) = self.arms.lock().unwrap().get(&key) {
            return arm.clone();
        }
        // Remember unsupported layers as well. A missing sleeve should
        // not cause a fresh resource read on each frame.
        let arm = Self::bake_arm(host, slim, left, choice).map(Arc::new);
        self.arms.lock().unwrap().insert(key, arm.clone());
        arm
    }

    fn bake_arm(host: &dyn ClientHost, slim: bool, left: bool, choice: u32) -> Option<ModelPart> {
        let layer = if slim {
            "minecraft:player_slim#main"
        } else {
            "minecraft:player#main"
        };
        let model = host.bake_layer(layer)?;
        let (arm_name, sleeve_name) = if left {
            ("left_arm", "left_sleeve")
        } else {
            ("right_arm", "right_sleeve")
        };
        let mut arm = model.get_child(arm_name)?.clone();
        // The draw pose is already at the arm model's origin, posed as
        // vanilla's arm; only the rest-pose outward turn remains.
        arm.x = 0.0;
        arm.y = 0.0;
        arm.z = 0.0;
        arm.x_rot = 0.0;
        arm.y_rot = 0.0;
        arm.z_rot = if left { -0.1 } else { 0.1 };
        // The draw call can succeed even on an empty model. Keep vanilla
        // rendering if a custom layer lacks a usable arm or sleeve.
        if !arm.visible || arm.skip_draw || arm.polygons.is_empty() {
            return None;
        }
        let sleeve = arm.get_child_mut(sleeve_name)?;
        if !sleeve.visible || sleeve.skip_draw || sleeve.polygons.is_empty() {
            return None;
        }
        sleeve.x = 0.0;
        sleeve.y = 0.0;
        sleeve.z = 0.0;
        sleeve.x_rot = 0.0;
        sleeve.y_rot = 0.0;
        sleeve.z_rot = 0.0;
        let faces: Vec<Face> = sleeve
            .polygons
            .iter()
            .map(|p| Face {
                corners: p.vertices.map(|v| (v.pos, [v.u, v.v])),
                normal: p.normal,
            })
            .collect();
        sleeve.polygons = geometry::extrude(&faces, geometry::depth_of(choice))
            .into_iter()
            .map(|f| {
                ModelPolygon::new(
                    f.corners
                        .map(|(pos, uv)| ModelVertex::new(pos, uv[0], uv[1])),
                    f.normal,
                )
            })
            .collect();
        Some(arm)
    }
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = registrar.register_setting(
            SettingSpec::toggle("enabled", format!("{MOD_ID}.setting.enabled"), true)
                .tooltip(format!("{MOD_ID}.setting.enabled.tooltip")),
        );
        let _ = registrar.register_setting(
            SettingSpec::choice(
                "depth",
                format!("{MOD_ID}.setting.depth"),
                geometry::DEPTHS
                    .iter()
                    .map(|d| format!("{MOD_ID}.setting.depth.{d}")),
                1,
            )
            .tooltip(format!("{MOD_ID}.setting.depth.tooltip")),
        );
    }

    fn model_baking_completed(&self, _: &mut dyn ClientHost, _: &mut ModelBakingCompletedEvent) {
        self.arms.lock().unwrap().clear();
    }

    fn render_arm(&self, host: &dyn ClientHost, event: &mut RenderArmEvent<'_>) -> Flow {
        if !host.setting_bool("enabled").unwrap_or(true) {
            return Flow::Continue;
        }
        let Some((sprite, slim)) = host.local_player_arm_skin() else {
            return Flow::Continue;
        };
        let choice = host.setting_choice("depth").unwrap_or(1);
        let Some(arm) = self.arm(host, slim, event.left, choice) else {
            return Flow::Continue;
        };
        if event.draw.model_part(&arm, sprite, 0xFFFFFF) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
}
