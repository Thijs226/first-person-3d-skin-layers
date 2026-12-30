fn draw_options(game: &mut Game<'_>, batch: &mut HudBatch) {
    crate::game::options::fp3d_runtime::after_draw_options(game, batch);
}
