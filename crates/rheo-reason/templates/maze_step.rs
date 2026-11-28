fn {step}({state}: &mut {state_ty}) {
    let (x, y) = (
        {state}.player.0 + {state}.dir.0,
        {state}.player.1 + {state}.dir.1,
    );
    if walkable({state}, x, y) {
        {state}.player = (x, y);
    }
}
