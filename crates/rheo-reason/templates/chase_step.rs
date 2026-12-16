fn {ghosts_start}({state}: &mut {state_ty}, count: i32) {
    {state}.ghosts.clear();
    for i in 0..count {
        let seed = GHOST_STARTS[(i as usize) % GHOST_STARTS.len()];
        {state}
            .ghosts
            .push(nearest_free({state}, seed.0, seed.1));
    }
}

fn {chase}({state}: &mut {state_ty}) {
    let target = {state}.player;
    let width = {state}.width;
    let height = {state}.height;
    for ghost in {state}.ghosts.iter_mut() {
        let dx = (target.0 - ghost.0).signum();
        let dy = (target.1 - ghost.1).signum();
        if dx != 0 && walkable_at(&{state}.walls, width, height, ghost.0 + dx, ghost.1) {
            *ghost = (ghost.0 + dx, ghost.1);
        } else if dy != 0 && walkable_at(&{state}.walls, width, height, ghost.0, ghost.1 + dy) {
            *ghost = (ghost.0, ghost.1 + dy);
        }
    }
}
