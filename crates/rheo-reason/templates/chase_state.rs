struct {state_ty} {
    width: i32,
    height: i32,
    walls: Vec<u8>,
    actor: (i32, i32),
    dir: (i32, i32),
    collectibles: Vec<(i32, i32)>,
    adversaries: Vec<(i32, i32)>,
    score: i64,
    over: bool,
}
