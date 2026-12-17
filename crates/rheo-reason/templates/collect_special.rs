fn {collect_special}({state}: &mut {state_ty}) {
    if let Some(at) = {state}
        .sparse
        .iter()
        .position(|cell| *cell == {state}.actor)
    {
        {state}.sparse.remove(at);
        {state}.score += {score}(2);
        {open_window}({state});
    }
}
