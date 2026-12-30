//! Independent 3D Skin Layers mod for Horizon: extrudes painted outer skin
//! layer texels into 3D slabs for both third-person player models (all players,
//! F5, and inventory preview) and your first-person arm.
//!
//! Two toggles are placed directly inside Options > Skin Customization:
//! 1. **3D Skin Layers** (`enabled`) — turns 3D outer skin layers on or off.
//! 2. **3D First-Person** (`first_person`) — requires 3D Skin Layers to be on
//!    and extrudes your arm's sleeve in first person.
//!
//! Slab depth (0.5, 1.0, 1.5, 2.0 texels) and the same toggles are also
//! available under Options > Mods > 3D Skin Layers > Config.

pub mod geometry;

use mod_api::{
    ClientHost, Hooks, ModelBakingCompletedEvent, Registrar, RegistrationContext,
    SettingChangedEvent, SettingSpec, SettingValue,
};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

pub const MOD_ID: &str = "first_person_3d_skin_layers";

static INITIALIZED: AtomicBool = AtomicBool::new(false);
static ENABLED: AtomicBool = AtomicBool::new(true);
static FIRST_PERSON: AtomicBool = AtomicBool::new(true);
static DEPTH_CHOICE: AtomicU32 = AtomicU32::new(1);
static EPOCH: AtomicU64 = AtomicU64::new(1);

pub fn is_initialized() -> bool {
    INITIALIZED.load(Ordering::Acquire)
}

pub fn init_settings(enabled: bool, first_person: bool, depth_choice: u32) {
    ENABLED.store(enabled, Ordering::Relaxed);
    FIRST_PERSON.store(first_person, Ordering::Relaxed);
    let clamped = if (depth_choice as usize) < geometry::DEPTHS.len() {
        depth_choice
    } else {
        1
    };
    DEPTH_CHOICE.store(clamped, Ordering::Relaxed);
    INITIALIZED.store(true, Ordering::Release);
    bump_epoch();
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn raw_first_person() -> bool {
    FIRST_PERSON.load(Ordering::Relaxed)
}

/// First-person 3D skin layers require 3D skin layers to be turned on.
pub fn first_person_enabled() -> bool {
    enabled() && raw_first_person()
}

pub fn depth_choice() -> u32 {
    DEPTH_CHOICE.load(Ordering::Relaxed)
}

pub fn depth() -> f32 {
    geometry::depth_of(depth_choice())
}

pub fn epoch() -> u64 {
    EPOCH.load(Ordering::Acquire)
}

pub fn bump_epoch() {
    EPOCH.fetch_add(1, Ordering::AcqRel);
}

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
    INITIALIZED.store(true, Ordering::Release);
    bump_epoch();
}

pub fn set_first_person(on: bool) {
    FIRST_PERSON.store(on, Ordering::Relaxed);
    INITIALIZED.store(true, Ordering::Release);
    bump_epoch();
}

pub fn set_depth_choice(choice: u32) {
    let clamped = if (choice as usize) < geometry::DEPTHS.len() {
        choice
    } else {
        1
    };
    DEPTH_CHOICE.store(clamped, Ordering::Relaxed);
    INITIALIZED.store(true, Ordering::Release);
    bump_epoch();
}

pub fn parse_bool_setting(raw: Option<&str>, default: bool) -> bool {
    match raw.map(str::trim) {
        Some("true" | "1" | "on") => true,
        Some("false" | "0" | "off") => false,
        _ => default,
    }
}

pub fn parse_depth_choice(raw: Option<&str>) -> u32 {
    let Some(text) = raw.map(str::trim) else {
        return 1;
    };
    if let Ok(index) = text.parse::<u32>()
        && (index as usize) < geometry::DEPTHS.len()
    {
        return index;
    }
    for (idx, d) in geometry::DEPTHS.iter().enumerate() {
        let key = format!("{MOD_ID}.setting.depth.{d}");
        if text == key || text == d.to_string() || text == format!("{d:.1}") {
            return idx as u32;
        }
    }
    1
}

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = registrar.register_setting(
            SettingSpec::toggle("enabled", format!("{MOD_ID}.setting.enabled"), true)
                .tooltip(format!("{MOD_ID}.setting.enabled.tooltip")),
        );
        let _ = registrar.register_setting(
            SettingSpec::toggle(
                "first_person",
                format!("{MOD_ID}.setting.first_person"),
                true,
            )
            .tooltip(format!("{MOD_ID}.setting.first_person.tooltip")),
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
        let _ = registrar.show_setting_when_choice(
            "first_person",
            "enabled",
            SettingValue::Toggle(true),
        );
        let _ =
            registrar.show_setting_when_choice("depth", "enabled", SettingValue::Toggle(true));
    }

    fn setting_changed(&self, host: &mut dyn ClientHost, _: &mut SettingChangedEvent<'_>) {
        let enabled = host.setting_bool("enabled").unwrap_or(true);
        let first_person = host.setting_bool("first_person").unwrap_or(true);
        let depth = host.setting_choice("depth").unwrap_or(1);
        init_settings(enabled, first_person, depth);
    }

    fn model_baking_completed(&self, _: &mut dyn ClientHost, _: &mut ModelBakingCompletedEvent) {
        bump_epoch();
    }
}
