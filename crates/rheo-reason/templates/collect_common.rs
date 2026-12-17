fn {collect_common}({state}: &mut {state_ty}) -> bool {
    if let Some(at) = {state}
        .collectibles
        .iter()
        .position(|cell| *cell == {state}.actor)
    {
        {state}.collectibles.remove(at);
        {state}.score += {score}(1);
        true
    } else {
        false
    }
}
