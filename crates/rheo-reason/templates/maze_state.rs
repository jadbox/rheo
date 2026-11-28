struct {state_ty} {
    width: i32,
    height: i32,
    walls: Vec<u8>,
    player: (i32, i32),
    dir: (i32, i32),
    pellets: Vec<(i32, i32)>,
    ghosts: Vec<(i32, i32)>,
    score: i64,
    over: bool,
}
