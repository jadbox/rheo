fn {bricks_fill}({state}: &mut {state_ty}) {
    {state}.bricks.clear();
    for row in 1..4.min({state}.height - 1) {
        for col in 1..({state}.width - 1) {
            {state}.bricks.push((col, row));
        }
    }
}

fn {collide}({state}: &mut {state_ty}) {
    if {state}.over || {state}.won {
        return;
    }
    if {state}.ball.1 >= {state}.height - 1 {
        {state}.over = true;
        return;
    }
    if {state}.ball.1 == {state}.height - 2
        && {state}.ball.0 >= {state}.paddle_x
        && {state}.ball.0 < {state}.paddle_x + {state}.paddle_w
        && {state}.dir.1 > 0
    {
        {state}.dir.1 = -{state}.dir.1;
    }
    if let Some(at) = {state}
        .bricks
        .iter()
        .position(|cell| *cell == {state}.ball)
    {
        {state}.bricks.remove(at);
        {state}.score += {score}(1);
        {state}.dir.1 = -{state}.dir.1;
        if {state}.bricks.is_empty() {
            {state}.won = true;
        }
    }
}
