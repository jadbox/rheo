fn {ghosts_start}({state}: &mut {state_ty}, count: i32) {
    {state}.ghosts.clear();
    {state}.modes.clear();
    for i in 0..count {
        let seed = GHOST_STARTS[(i as usize) % GHOST_STARTS.len()];
        {state}
            .ghosts
            .push(nearest_free({state}, seed.0, seed.1));
        {state}.modes.push(MODE_PURSUE);
    }
}

fn ghost_distances({state}: &{state_ty}, target: (i32, i32)) -> Vec<i32> {
    let width = {state}.width;
    let height = {state}.height;
    let mut dist = vec![i32::MAX; (width * height) as usize];
    let mut queue = std::collections::VecDeque::new();
    dist[(target.1 * width + target.0) as usize] = 0;
    queue.push_back(target);
    while let Some((x, y)) = queue.pop_front() {
        let here = dist[(y * width + x) as usize];
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let mut nx = x + dx;
            let ny = y + dy;
            if ny < 0 || ny >= height {
                continue;
            }
            if nx < 0 || nx >= width {
                if ny == PORTAL_ROW {
                    nx = (nx + width) % width;
                } else {
                    continue;
                }
            }
            if !walkable_at(&{state}.walls, width, height, nx, ny) {
                continue;
            }
            let at = (ny * width + nx) as usize;
            if dist[at] > here + 1 {
                dist[at] = here + 1;
                queue.push_back((nx, ny));
            }
        }
    }
    dist
}

fn {chase}({state}: &mut {state_ty}) {
    if {state}.mode_window > 0 {
        {state}.mode_window -= 1;
        if {state}.mode_window == 0 {
            for mode in {state}.modes.iter_mut() {
                if *mode == MODE_EVADE {
                    *mode = MODE_PURSUE;
                }
            }
        }
    }
    let width = {state}.width;
    let height = {state}.height;
    let pursue_dist = ghost_distances({state}, {state}.player);
    for index in 0..{state}.ghosts.len() {
        let mode = {state}
            .modes
            .get(index)
            .copied()
            .unwrap_or(MODE_PURSUE);
        let home = GHOST_STARTS[index % GHOST_STARTS.len()];
        let ghost = {state}.ghosts[index];
        if mode == MODE_RETURN && ghost == home {
            {state}.modes[index] = MODE_PURSUE;
            continue;
        }
        let dist = if mode == MODE_RETURN {
            ghost_distances({state}, home)
        } else {
            pursue_dist.clone()
        };
        let here = dist[(ghost.1 * width + ghost.0) as usize];
        let mut best = ghost;
        let mut best_dist = here;
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let mut nx = ghost.0 + dx;
            let ny = ghost.1 + dy;
            if ny < 0 || ny >= height {
                continue;
            }
            if nx < 0 || nx >= width {
                if ny == PORTAL_ROW {
                    nx = (nx + width) % width;
                } else {
                    continue;
                }
            }
            if !walkable_at(&{state}.walls, width, height, nx, ny) {
                continue;
            }
            let distance = dist[(ny * width + nx) as usize];
            let better = if mode == MODE_EVADE {
                distance > best_dist
            } else {
                distance < best_dist
            };
            if better {
                best_dist = distance;
                best = (nx, ny);
            }
        }
        if best != ghost {
            {state}.ghosts[index] = best;
            if mode == MODE_RETURN && best == home {
                {state}.modes[index] = MODE_PURSUE;
            }
        }
    }
}
