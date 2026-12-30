fn options_mouse(
    game: &mut Game<'_>,
    pressed: bool,
    right: bool,
) -> ::core::ops::ControlFlow<Result<()>> {
    crate::game::options::fp3d_runtime::on_options_mouse(game, pressed, right)
}
