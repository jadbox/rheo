fn role_distances({state}: &{state_ty}, target: (i32, i32)) -> Vec<i32> {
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
