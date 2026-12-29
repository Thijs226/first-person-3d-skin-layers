# First-Person 3D Skin Layers

A Horizon client mod that extrudes the first-person arm's sleeve texels
into 3D slabs, so your sleeve has the same depth in first person that
Horizon's built-in 3D skin layers give it in third person.

## Why a mod?

Horizon has built-in 3D skin layers (Options → Skin Customization →
3D Skin Layers, `threeDSkinLayers`), but they only apply to the player
model. The first-person arm stayed flat. A native fix with configurable
depth was proposed upstream in
[PR #30711](https://github.com/horizon-rust/horizon/pull/30711)
(issue #30683); it was closed with the direction to do this as a mod
instead. This mod adds first-person extrusion with adjustable depth.

Enable both the built-in option (third person, other players) and this
mod (your first-person arm) for the full effect.

## Settings

Options → Mods → First-Person 3D Skin Layers → Config

- **First-person 3D skin layers** is on by default.
- **Slab depth** offers 0.5, 1.0, 1.5 and 2.0 texels. The default is 1.0.

## How it works

The mod API's `render_arm` hook fires before the first-person arm is
drawn (empty main hand, and the arms under a held map — every case
where vanilla draws the arm), with the draw pose at the arm model's
origin. The mod bakes the vanilla player layer
(`minecraft:player#main` / `minecraft:player_slim#main`), replaces the
sleeve part's flat polygons with one slab per skin texel pushed out
along each face's normal (`src/geometry.rs`), draws the arm with the
local player's skin sprite (`local_player_arm_skin`), and cancels
vanilla's flat arm. The mod reuses the baked arm for each hand, model
and depth until resources reload. Each slab wall samples its own pixel center so a
transparent neighbor cannot erase a painted edge.

## Known limits

- If the arm, sleeve or texture is unavailable, the vanilla arm stays visible.
  This can happen when another mod supplies a standalone dynamic skin that
  Horizon cannot draw through the model-part hook.
- The mod API exposes the arm sprite's name, not the skin's pixels, so
  every sleeve texel gets a slab, even when transparent. Transparent texels
  rely on the entity cutout render type discarding their faces, as the
  flat sleeve's transparent texels already vanish. If a skin's sleeve
  is mostly transparent, this still draws (invisible) geometry.
- First person only, by design. Other players and third person are the
  built-in option's job.
- The mod has its own toggle and depth. Its settings are independent of
  the built-in third-person option.

## Build and install

Use the Horizon version pinned in `horizon-mod.toml`. From the mod directory
with Rust 1.99.1 installed, run the following commands.

```sh
cargo install --locked --git https://github.com/horizon-rust/horizon --rev a397caeaceaf33013856fcc42e439022effa5edb cargo-horizon-mod
cargo horizon-mod build
```

Install `target/horizon-mod/first_person_3d_skin_layers.hmod` through the
launcher's Mods page and enable it. Horizon builds the native code on
your machine. Only approve native code you trust.

See [Testing](TESTING.md) for standalone tests and in-game checks.

## License

LGPL-3.0-or-later, same as Horizon. See `LICENSE`.
