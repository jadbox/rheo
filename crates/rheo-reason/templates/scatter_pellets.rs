fn {spawn}({state}: &mut {state_ty}) {
    {state}.pellets.clear();
    {state}.special.clear();
    for cell in SPECIAL_CELLS.iter() {
        if walkable({state}, cell.0, cell.1) && *cell != {state}.player {
            {state}.special.push(*cell);
        }
    }
    for y in 0..{state}.height {
        for x in 0..{state}.width {
            let at = (x, y);
            if walkable({state}, x, y)
                && at != {state}.player
                && !SPECIAL_CELLS.contains(&at)
            {
                {state}.pellets.push(at);
            }
        }
    }
}
