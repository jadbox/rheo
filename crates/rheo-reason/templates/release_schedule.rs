const RELEASE_INTERVAL: u32 = {release_interval};

fn {release_adversaries}({state}: &mut {state_ty}) {
    while {state}.released.len() < {state}.adversaries.len() {
        {state}.released.push(false);
    }
    let interval = RELEASE_INTERVAL.max(1);
    for index in 0..{state}.adversaries.len() {
        if !{state}.released[index]
            && {state}.tick >= interval.wrapping_mul(index as u32)
        {
            {state}.released[index] = true;
        }
    }
}
