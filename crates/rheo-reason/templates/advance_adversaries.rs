fn {advance_adversaries}({state}: &mut {state_ty}) {
    if std::env::var_os("RHEO_FREEZE_ADVERSARIES").is_some() {
        return;
    }
    let width = {state}.width;
    let height = {state}.height;
    let pursue_dist = role_distances({state}, {state}.actor);
    for index in 0..{state}.adversaries.len() {
        if !{state}.released.get(index).copied().unwrap_or(true) {
            continue;
        }
        let mode = {state}
            .modes
            .get(index)
            .copied()
            .unwrap_or(MODE_PURSUE);
        let home = ADVERSARY_STARTS[index % ADVERSARY_STARTS.len()];
        let adversary = {state}.adversaries[index];
        if mode == MODE_RETURN && adversary == home {
            {transition_mode}({state}, index, "home");
            continue;
        }
        let dist = if mode == MODE_RETURN {
            role_distances({state}, home)
        } else {
            pursue_dist.clone()
        };
        let here = dist[(adversary.1 * width + adversary.0) as usize];
        let mut best = adversary;
        let mut best_dist = here;
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let mut nx = adversary.0 + dx;
            let ny = adversary.1 + dy;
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
        if best != adversary {
            {state}.adversaries[index] = best;
            if mode == MODE_RETURN && best == home {
                {transition_mode}({state}, index, "home");
            }
        }
    }
}
