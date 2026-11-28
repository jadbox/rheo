fn {contact}({state}: &mut {state_ty}) {
    if {state}.ghosts.iter().any(|ghost| *ghost == {state}.player) {
        {state}.over = true;
    }
}
