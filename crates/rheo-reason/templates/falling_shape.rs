fn shape(kind: u8, rot: u8) -> [(i32, i32); 4] {
    let base: [(i32, i32); 4] = match kind % {kinds} {
        0 => [(0, 0), (1, 0), (2, 0), (3, 0)],
        1 => [(0, 0), (1, 0), (0, 1), (1, 1)],
        2 => [(0, 0), (1, 0), (2, 0), (1, 1)],
        3 => [(0, 0), (1, 0), (1, 1), (2, 1)],
        _ => [(1, 0), (2, 0), (0, 1), (1, 1)],
    };
    let mut cells = base;
    for _ in 0..(rot % 4) {
        cells = cells.map(|(x, y)| (-y, x));
    }
    let min_x = cells.iter().map(|(x, _)| *x).min().unwrap_or(0);
    let min_y = cells.iter().map(|(_, y)| *y).min().unwrap_or(0);
    cells.map(|(x, y)| (x - min_x, y - min_y))
}

fn occupied({state}: &{state_ty}, x: i32, y: i32) -> bool {
    x < 0
        || x >= {state}.width
        || y >= {state}.height
        || (y >= 0 && {state}.cells[(y * {state}.width + x) as usize] != 0)
}

fn fits({state}: &{state_ty}, kind: u8, rot: u8, px: i32, py: i32) -> bool {
    shape(kind, rot)
        .iter()
        .all(|(x, y)| !occupied({state}, px + x, py + y))
}
