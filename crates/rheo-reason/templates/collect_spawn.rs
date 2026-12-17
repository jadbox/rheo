fn {spawn}({state}: &mut {state_ty}) {
    {state}.collectibles.clear();
    for y in 0..{state}.height {
        for x in 0..{state}.width {
            let at = (x, y);
            if walkable({state}, x, y) && at != {state}.actor {
                {state}.collectibles.push(at);
            }
        }
    }
}
