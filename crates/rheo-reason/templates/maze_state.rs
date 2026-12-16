const WINDOW_TICKS: u32 = 24;
const MODE_PURSUE: u8 = 0;
const MODE_EVADE: u8 = 1;
const MODE_RETURN: u8 = 2;

struct {state_ty} {
    width: i32,
    height: i32,
    walls: Vec<u8>,
    player: (i32, i32),
    dir: (i32, i32),
    pellets: Vec<(i32, i32)>,
    special: Vec<(i32, i32)>,
    ghosts: Vec<(i32, i32)>,
    modes: Vec<u8>,
    mode_window: u32,
    score: i64,
    over: bool,
}
