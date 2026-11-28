struct {state_ty} {
    width: i32,
    height: i32,
    {body}: Vec<{point}>,
    dir: {point},
    pending: {point},
    {spawn}: {point},
    seed: u64,
    score: i64,
}
