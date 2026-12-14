struct {state_ty} {
    width: i32,
    height: i32,
    paddle_x: i32,
    paddle_w: i32,
    ball: (i32, i32),
    dir: (i32, i32),
    bricks: Vec<(i32, i32)>,
    score: i64,
    won: bool,
    over: bool,
}
