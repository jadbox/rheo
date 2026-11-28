fn {spawn}({state}: &mut {state_ty}) {
    {state}.seed = {state}
        .seed
        .wrapping_mul({multiplier})
        .wrapping_add({increment});
    {state}.kind = (({state}.seed >> 33) % {kinds}) as u8;
    {state}.rot = 0;
    {state}.px = {state}.width / 2 - 1;
    {state}.py = 0;
    if !fits({state}, {state}.kind, {state}.rot, {state}.px, {state}.py) {
        {state}.over = true;
    }
}
