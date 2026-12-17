const START_LIVES: u32 = {start_lives};

fn {lose_life}({state}: &mut {state_ty}) -> bool {
    if {state}.lives > 0 {
        {state}.lives -= 1;
    }
    {state}.lives == 0
}
