fn {clear}({state}: &mut {state_ty}) -> i64 {
    let width = {state}.width as usize;
    let mut kept: Vec<u8> = Vec::with_capacity({state}.cells.len());
    let mut cleared = 0i64;
    for row in 0..{state}.height as usize {
        let line = &{state}.cells[row * width..(row + 1) * width];
        if line.iter().all(|cell| *cell != 0) {
            cleared += 1;
        } else {
            kept.extend_from_slice(line);
        }
    }
    while kept.len() < {state}.cells.len() {
        kept.splice(0..0, std::iter::repeat(0).take(width));
    }
    {state}.cells = kept;
    cleared
}
