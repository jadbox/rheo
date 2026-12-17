fn {advance_clock}({state}: &mut {state_ty}) {
    {state}.tick = {state}.tick.wrapping_add(1);
}
