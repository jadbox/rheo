fn {collect}({state}: &mut {state_ty}) {
    if let Some(at) = {state}
        .pellets
        .iter()
        .position(|cell| *cell == {state}.player)
    {
        {state}.pellets.remove(at);
        {state}.score += {score}(1);
    }
    if {state}.ghosts.iter().any(|ghost| *ghost == {state}.player) {
        {state}.over = true;
    }
}
