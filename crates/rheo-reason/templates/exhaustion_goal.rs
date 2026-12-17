fn {goal_met}({state}: &{state_ty}) -> bool {
    {state}.collectibles.is_empty() && {state}.sparse.is_empty()
}
