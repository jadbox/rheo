fn {spawn}({state}: &mut {state_ty}) {
    {state}.collectibles.clear();
    {state}.sparse.clear();
    for cell in SPARSE_CELLS.iter() {
        if walkable({state}, cell.0, cell.1) && *cell != {state}.actor {
            {state}.sparse.push(*cell);
        }
    }
    for y in 0..{state}.height {
        for x in 0..{state}.width {
            let at = (x, y);
            if walkable({state}, x, y)
                && at != {state}.actor
                && !SPARSE_CELLS.contains(&at)
            {
                {state}.collectibles.push(at);
            }
        }
    }
}
