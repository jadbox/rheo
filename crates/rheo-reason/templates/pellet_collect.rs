fn {collect}({state}: &mut {state_ty}) {
    if let Some(at) = {state}
        .pellets
        .iter()
        .position(|cell| *cell == {state}.player)
    {
        {state}.pellets.remove(at);
        {state}.score += {score}(1);
    }
}

fn {won}({state}: &{state_ty}) -> bool {
    {state}.pellets.is_empty()
}
