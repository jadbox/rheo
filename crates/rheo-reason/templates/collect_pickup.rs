fn {collect_at_actor}({state}: &mut {state_ty}) {
    if let Some(at) = {state}
        .collectibles
        .iter()
        .position(|cell| *cell == {state}.actor)
    {
        {state}.collectibles.remove(at);
        {state}.score += {score}(1);
    }
}
