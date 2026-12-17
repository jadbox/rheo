fn walls(width: i32, height: i32) -> Vec<u8> {
    let mut walls = vec![0u8; (width * height) as usize];
    for (y, row) in LAYOUT.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if ch == '#' && y < height as usize && x < width as usize {
                walls[y * width as usize + x] = 1;
            }
        }
    }
    walls
}

fn walkable_at(walls: &[u8], width: i32, height: i32, x: i32, y: i32) -> bool {
    x >= 0
        && y >= 0
        && x < width
        && y < height
        && walls[(y * width + x) as usize] == 0
}

fn walkable({state}: &{state_ty}, x: i32, y: i32) -> bool {
    walkable_at(&{state}.walls, {state}.width, {state}.height, x, y)
}

fn nearest_free({state}: &{state_ty}, x: i32, y: i32) -> (i32, i32) {
    let mut best = (x, y);
    let mut best_distance = i32::MAX;
    for cy in 0..{state}.height {
        for cx in 0..{state}.width {
            if walkable({state}, cx, cy) {
                let distance = (cx - x).abs() + (cy - y).abs();
                if distance < best_distance {
                    best_distance = distance;
                    best = (cx, cy);
                }
            }
        }
    }
    best
}
