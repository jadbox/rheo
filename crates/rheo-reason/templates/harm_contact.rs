fn {on_harm_contact}({state}: &mut {state_ty}) {
    if {lose_life}({state}) {
        {state}.over = true;
    } else {
        {respawn_actor}({state});
    }
}
