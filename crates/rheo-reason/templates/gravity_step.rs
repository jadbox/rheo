fn {step}({state}: &mut {state_ty}) {
    if fits({state}, {state}.kind, {state}.rot, {state}.px, {state}.py + 1) {
        {state}.py += 1;
    } else {
        {lock}({state});
        {spawn}({state});
    }
}
