fn {spawn}({state}: &mut {state_ty}) {
    {state}.pellets.clear();
    for y in 0..{state}.height {
        for x in 0..{state}.width {
            if walkable({state}, x, y) && (x, y) != {state}.player {
                {state}.pellets.push((x, y));
            }
        }
    }
}
