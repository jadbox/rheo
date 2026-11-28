fn {delta}(key: u8) -> Option<{point}> {
    match key {
        {up} => Some((0, -1)),
        {down} => Some((0, 1)),
        {left} => Some((-1, 0)),
        {right} => Some((1, 0)),
        _ => None,
    }
}
