struct {state_ty} {
    width: i32,
    height: i32,
    cells: Vec<u8>,
    px: i32,
    py: i32,
    kind: u8,
    rot: u8,
    seed: u64,
    score: i64,
    over: bool,
}
