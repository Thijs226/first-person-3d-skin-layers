# Testing first-person sleeves

Run the geometry tests from the project root with Rust 2024 edition support.
They do not require the Horizon SDK.

```sh
rustc --edition 2024 --test src/geometry.rs -o /tmp/geo-tests && /tmp/geo-tests
```

For a client check, [build and install the mod](README.md#build-and-install)
in a test instance on the pinned Horizon version.

1. Use a wide skin with a contrasting sleeve, including a transparent gap.
   With an empty main hand, toggle the mod off and on. The base arm stays
   visible. The painted edges gain depth and the gap stays transparent.
2. Try all four depths under **Options > Mods > First-Person 3D Skin Layers
   > Config**. Check the sides of each colored pixel at an angle.
3. Switch main hands and hold a map to check both sleeves. Repeat with a
   slim skin. Check that the left and right textures stay on the correct arm.
4. Reload resources with F3+T and switch depths again. The arm should use
   the current resources. Turning the mod off should restore vanilla arms.
