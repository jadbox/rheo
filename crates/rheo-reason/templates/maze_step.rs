fn {step}({state}: &mut {state_ty}) {
    let mut x = {state}.player.0 + {state}.dir.0;
    let y = {state}.player.1 + {state}.dir.1;
    if y == PORTAL_ROW && {state}.dir.0 != 0 {
        if x < 0 {
            x = {state}.width - 1;
        } else if x >= {state}.width {
            x = 0;
        }
    }
    if walkable({state}, x, y) {
        {state}.player = (x, y);
    }
}
