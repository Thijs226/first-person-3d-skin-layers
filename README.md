# 3D Skin Layers (Independent & First-Person)

An independent Horizon client mod that extrudes painted outer skin layer
texels into 3D pixel slabs — for all player models in third person (other
players, F5 view, and inventory preview) **and** for your arm in first
person.

## Features

- **Independent 3D skin layers**: handles outer-layer extrusion (hat,
  jacket, sleeves, pants, and split-limb bend overlays) itself using
  64×64 RGBA pixel alpha data, working across downloaded skins, offline
  launcher skins, vanilla default skins, and resource-pack skins.
- **Pixel-aware extrusion**: only painted texels (`alpha > 8`) emit 3D
  slabs, keeping transparent gaps open and omitting hidden internal walls
  between adjacent painted pixels.
- **Armor-compatible sizing**: 3D slab walls anchor flush to the inner
  body surface and stay strictly inside helmets, chestplates, leggings,
  boots, and worn heads across all depth settings without clipping
  through armor.
- **First-person 3D arm sleeve**: extrudes your empty main hand and both
  arms holding a map while preserving the vanilla arm pivot, pose, and
  Skin Customization sleeve toggles.

## Settings

### Options → Skin Customization

Two settings are added directly inside **Options → Skin Customization**:

1. **3D Skin Layers** (`ON` by default) — turns 3D outer skin layers on
   or off for all player models and previews.
2. **3D First-Person** (`ON` by default) — shows 3D skin layers on your
   arm in first person. Requires **3D Skin Layers** to be turned **ON**
   (automatically disabled and greyed out when **3D Skin Layers** is
   `OFF`).

### Options → Mods → 3D Skin Layers → Config

The same two toggles plus configurable slab depth are also available
under the mod's config page:

- **3D Skin Layers** (`ON` / `OFF`)
- **3D First-Person** (shown when **3D Skin Layers** is `ON`)
- **Slab depth**: `0.5`, `1.0` (default), `1.5`, or `2.0` texels (shown
  when **3D Skin Layers** is `ON`).

## How it works

The mod combines `mod_api` settings registration (`src/lib.rs`) with
pure, standalone extrusion geometry (`src/geometry.rs`) and four Horizon
native-route mixins (`src/runtime.rs`, `src/mixins/`):

- `skin_3d_model_body` — builds and caches pixel-accurate extruded 3D
  outer layers for players and previews independently of Horizon's
  built-in `threeDSkinLayers` toggle, including default/resource-pack
  skins read from `HudAtlas`.
- `first_person_arm` — renders the extruded first-person arm sleeve when
  both **3D Skin Layers** and **3D First-Person** are enabled, respecting
  vanilla's `Left Sleeve` / `Right Sleeve` visibility toggles and
  preserving `RenderArmEvent` compatibility.
- `draw_options` & `options_mouse` — place and handle the **3D Skin
  Layers** and **3D First-Person** toggles directly in **Options → Skin
  Customization**, persisted in the mod's own settings.

## Build and install

### Install a pre-packed `.hmod`

1. Download `first_person_3d_skin_layers.hmod` from GitHub Releases (or
   the CI workflow artifact).
2. Install it through Horizon Launcher's **Mods** page, or copy it into
   `<horizon-instance>/horizon-native-mods/first_person_3d_skin_layers.hmod`
   and enable `mod.first_person_3d_skin_layers:true` in
   `horizon-mods.txt`.
3. Rebuild native mods in Horizon Launcher (or run
   `horizon-launcher native-build --trust-native-code`).

### Build from source

Because this mod uses Horizon native-route mixins (`[[native.mixin]]`),
compile it with **Horizon Launcher** against the pinned Horizon version
in `horizon-mod.toml`:

```sh
horizon-launcher rust install
horizon-launcher native-lock .
horizon-launcher native-build . --trust-native-code -v
```

Horizon compiles native code on your machine; only approve native code
you trust.

See [TESTING.md](TESTING.md) for standalone geometry tests and in-game
verification steps.

## License

LGPL-3.0-or-later, same as Horizon. See `LICENSE`.
