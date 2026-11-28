fn {lock}({state}: &mut {state_ty}) {
    for (x, y) in shape({state}.kind, {state}.rot) {
        let cx = {state}.px + x;
        let cy = {state}.py + y;
        if cy >= 0 && cy < {state}.height && cx >= 0 && cx < {state}.width {
            {state}.cells[(cy * {state}.width + cx) as usize] = {state}.kind + 1;
        }
    }
    let cleared = {clear}({state});
    {state}.score += {score}(cleared);
}
