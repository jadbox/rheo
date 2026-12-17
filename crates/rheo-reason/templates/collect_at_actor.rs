fn {collect_at_actor}({state}: &mut {state_ty}) {
    if {collect_common}({state}) {
        return;
    }
    {collect_special}({state});
}
