fn {resolve_contact}({state}: &mut {state_ty}) {
    if {state}
        .adversaries
        .iter()
        .any(|adversary| *adversary == {state}.actor)
    {
        {state}.over = true;
    }
}
