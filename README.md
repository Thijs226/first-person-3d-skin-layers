# First-Person 3D Skin Layers

A Horizon client mod that extrudes the first-person arm's sleeve texels
into 3D slabs, so your sleeve has the same depth in first person that
Horizon's built-in 3D skin layers give it in third person.

## Why a mod?

Horizon has built-in 3D skin layers (Options → Skin Customization →
3D Skin Layers, `threeDSkinLayers`), but they only apply to the player
model — the first-person arm stayed flat. A native fix with configurable
depth was proposed upstream in
[PR #30711](https://github.com/horizon-rust/horizon/pull/30711)
(issue #30683); it was closed with the direction to do this as a mod
instead. This mod is that route: first-person extrusion plus the same
configurable depth (0.5 / 1.0 / 1.5 / 2.0 texels).

Enable both the built-in option (third person, other players) and this
mod (your first-person arm) for the full effect.

## Settings

Options → Mods → First-Person 3D Skin Layers → Config:

- **First-person 3D skin layers** — on/off (default on).
- **Slab depth** — 0.5 / 1.0 / 1.5 / 2.0 texels (default 1.0, the depth
  the 3D Skin Layers mod uses). Match it to your built-in
  `threeDSkinLayersDepth` if you set one.

## How it works

The mod API's `render_arm` hook fires before the first-person arm is
drawn (empty main hand, and the arms under a held map — every case
where vanilla draws the arm), with the draw pose at the arm model's
origin. The mod bakes the vanilla player layer
(`minecraft:player#main` / `minecraft:player_slim#main`), replaces the
sleeve part's flat polygons with one slab per skin texel pushed out
along each face's normal (`src/geometry.rs`), draws the arm with the
local player's skin sprite (`local_player_arm_skin`), and cancels
vanilla's flat arm. Baked arms are cached per (slim, left, depth).

## Known limits

- The mod API exposes the arm sprite's name, not the skin's pixels, so
  every sleeve texel gets a slab, painted or not. Transparent texels
  rely on the entity cutout render type discarding their faces, as the
  flat sleeve's transparent texels already vanish. If a skin's sleeve
  is mostly transparent, this still draws (invisible) geometry.
- First person only, by design. Other players and third person are the
  built-in option's job.
- The mod cannot read the built-in `threeDSkinLayers` /
  `threeDSkinLayersDepth` options, hence its own toggle and depth.

## Build / install

Native mod: the launcher compiles the Rust source against the Horizon
build pinned in `horizon-mod.toml` (`[native]`). To build locally you
need the mod tool:

```sh
cargo install --locked --path crates/cargo-horizon-mod  # from a Horizon checkout
cargo horizon-mod build   # packs target/horizon-mod/*.hmod, fetches the SDK
cargo horizon-mod run -- --resources /path/to/prepared/resources
```

Build status: compile-verified against the pinned SDK (Horizon nightly
`a397caeaceaf`, 2026-12-28): `cargo horizon-mod build` produces
`target/horizon-mod/first_person_3d_skin_layers.hmod` and the native
library cleanly. Geometry tests pass (4 tests, command below).

`cargo horizon-mod update` moves the pin to a newer Horizon build.
Share the `.hmod`, not a compiled library. Native mods run with the
player's rights and need the launcher's native-code trust opt-in.

Geometry tests (no SDK needed):

```sh
rustc --edition 2024 --test src/geometry.rs -o /tmp/geo_test && /tmp/geo_test
```

## License

LGPL-3.0-or-later, same as Horizon. See `LICENSE`.
