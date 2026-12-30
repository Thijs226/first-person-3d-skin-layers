fn first_person_arm(
    game: &Game<'_>,
    left: bool,
    m: glam::Mat4,
    light: u32,
    partial: f32,
    out: &mut Vec<Vertex>,
) -> ::core::ops::ControlFlow<()> {
    crate::game::options::fp3d_runtime::first_person_arm(game, left, m, light, partial, out)
}
