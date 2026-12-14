fn {paddle_move}({state}: &mut {state_ty}, dx: i32) {
    let max = {state}.width - {state}.paddle_w;
    {state}.paddle_x = ({state}.paddle_x + dx).clamp(0, max);
}

fn {step}({state}: &mut {state_ty}) {
    let (mut x, mut y) = (
        {state}.ball.0 + {state}.dir.0,
        {state}.ball.1 + {state}.dir.1,
    );
    let (mut dx, mut dy) = {state}.dir;
    if x <= 0 || x >= {state}.width - 1 {
        dx = -dx;
        x = ({state}.ball.0 + dx).clamp(0, {state}.width - 1);
    }
    if y <= 0 {
        dy = -dy;
        y = 1;
    }
    if y >= {state}.height - 1 {
        dy = dy.abs();
        y = {state}.height - 1;
    }
    {state}.ball = (x, y);
    {state}.dir = (dx, dy);
}
