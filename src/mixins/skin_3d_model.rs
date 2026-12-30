fn skin_3d_model(
    game: &Game<'_>,
    kind: &std::sync::Arc<horizon_client::mobs::MobType>,
    skin: &str,
    slim: bool,
) -> ::core::ops::ControlFlow<Option<std::sync::Arc<horizon_client::mobs::Part>>> {
    ::core::ops::ControlFlow::Break(crate::game::options::fp3d_runtime::skin_3d_model(
        game, kind, skin, slim,
    ))
}
