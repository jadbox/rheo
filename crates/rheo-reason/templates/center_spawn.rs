fn {spawn}({state}: &mut {state_ty}) {
    {state}.paddle_x = ({state}.width - {state}.paddle_w) / 2;
    {state}.ball = ({state}.width / 2, {state}.height / 2);
    {state}.dir = (1, -1);
}
