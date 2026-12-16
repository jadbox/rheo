fn maze(width: i32, height: i32) -> Vec<u8> {
    let mut walls = vec![0u8; (width * height) as usize];
    if width == 28 && height == 31 {
        // Canonical Pac-Man-shaped corridors: double outer lanes, mirrored
        // side blocks, and a central chamber. Every border cell is wall.
        const CLASSIC: [&str; 31] = [
            "############################",
            "#............##............#",
            "#.####.#####.##.#####.####.#",
            "#o####.#####.##.#####.####o#",
            "#.####.#####.##.#####.####.#",
            "#..........................#",
            "#.####.##.########.##.####.#",
            "#.####.##.########.##.####.#",
            "#......##....##....##......#",
            "######.#####.##.#####.######",
            "######.#####.##.#####.######",
            "######.##..........##.######",
            "######.##.########.##.######",
            "######.##.########.##.######",
            "######....########....######",
            "######.##.########.##.######",
            "######.##.########.##.######",
            "######.##..........##.######",
            "######.##.########.##.######",
            "######.##.########.##.######",
            "#............##............#",
            "#.####.#####.##.#####.####.#",
            "#.####.#####.##.#####.####.#",
            "#o..##.......##.......##..o#",
            "###.##.##.########.##.##.###",
            "###.##.##.########.##.##.###",
            "#......##....##....##......#",
            "#.##########.##.##########.#",
            "#.##########.##.##########.#",
            "#..........................#",
            "############################",
        ];
        for (y, row) in CLASSIC.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                if ch == '#' {
                    walls[y * width as usize + x] = 1;
                }
            }
        }
        return walls;
    }
    for x in 0..width {
        walls[x as usize] = 1;
        walls[((height - 1) * width + x) as usize] = 1;
    }
    for y in 0..height {
        walls[(y * width) as usize] = 1;
        walls[(y * width + width - 1) as usize] = 1;
    }
    // Pillars every four cells leave two-cell corridors, mirrored on x.
    let mut y = 3;
    while y < height - 3 {
        let mut x = 3;
        while x < width / 2 {
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                walls[((y + dy) * width + x + dx) as usize] = 1;
                walls[((y + dy) * width + (width - 1 - x - dx)) as usize] = 1;
            }
            x += 4;
        }
        y += 4;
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
