const WINDOW_TICKS: u32 = 24;
const MODE_PURSUE: u8 = 0;
const MODE_EVADE: u8 = 1;
const MODE_RETURN: u8 = 2;

struct {state_ty} {
    width: i32,
    height: i32,
    walls: Vec<u8>,
    actor: (i32, i32),
    dir: (i32, i32),
    collectibles: Vec<(i32, i32)>,
    sparse: Vec<(i32, i32)>,
    adversaries: Vec<(i32, i32)>,
    modes: Vec<u8>,
    mode_window: u32,
    score: i64,
    over: bool,
}
