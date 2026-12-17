fn {resolve_contact}({state}: &mut {state_ty}) {
    for index in 0..{state}.adversaries.len() {
        if {state}.adversaries[index] != {state}.actor {
            continue;
        }
        if {on_mode_contact}({state}, index) {
            return;
        }
        {on_harm_contact}({state});
        return;
    }
}
