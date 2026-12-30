# Testing 3D Skin Layers

## Standalone geometry tests

Run the pure-Rust geometry tests from the project root with Rust 2024
edition support. They require no Horizon SDK.

```sh
rustc --edition 2024 --test src/geometry.rs -o /tmp/geo-tests && /tmp/geo-tests
```

## In-game verification

Build and install the mod in a Horizon instance on the pinned build
(`horizon-mod.toml`), then verify:

1. **Options → Skin Customization**:
   - Confirm both **3D Skin Layers** and **3D First-Person** appear in
     the 2-column grid (with **3D First-Person** beside **Main Hand**).
   - Toggle **3D Skin Layers** to **OFF**: **3D First-Person** must
     switch to **OFF** and become greyed out / non-clickable.
   - Toggle **3D Skin Layers** back to **ON**: **3D First-Person**
     becomes active again.
2. **Third-person & inventory preview**:
   - Press F5 (back and front view) and open the inventory preview.
   - With **3D Skin Layers: ON**, hat, jacket, sleeves, and pants render
     as extruded 3D pixel slabs with transparent gaps open.
   - With **3D Skin Layers: OFF**, outer layers return to flat vanilla
     boxes immediately.
3. **First-person arm**:
   - With an empty main hand (and while holding a map), verify extruded
     3D sleeve slabs appear on your arm only when **both** **3D Skin
     Layers** and **3D First-Person** are **ON**.
   - Turn **3D First-Person: OFF** while keeping **3D Skin Layers: ON**:
     the first-person arm becomes flat while third-person stays 3D.
   - Toggle **Right Sleeve** / **Left Sleeve** in Skin Customization and
     verify the first-person sleeve hides and reappears accordingly.
4. **Mod config & icon**:
   - Open **Options → Mods**, verify the **3D Skin Layers** icon and
     entry render cleanly, and try all four slab depths (`0.5`, `1.0`,
     `1.5`, `2.0`) under **Config**.
