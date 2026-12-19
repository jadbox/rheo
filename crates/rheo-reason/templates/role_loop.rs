fn main() {
    let demo = std::env::var_os("{demo_var}").is_some();
    let frame_limit = std::env::var("RHEO_FRAMES")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(if demo { {demo_frames} } else { u32::MAX });
    let trace = std::env::var_os("RHEO_TRACE").is_some();
    let tick_ms = std::env::var("RHEO_TICK_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or({tick_ms});
    let key_script: Vec<(u32, u8)> = std::env::var("RHEO_KEY_SCRIPT")
        .ok()
        .map(|spec| {
            spec.split(',')
                .filter_map(|entry| {
                    let (at, key) = entry.trim().split_once(':')?;
                    let at = at.trim().parse::<u32>().ok()?;
                    let key = match key.trim().to_ascii_lowercase().as_str() {
                        "w" | "up" => b'w',
                        "s" | "down" => b's',
                        "a" | "left" => b'a',
                        "d" | "right" => b'd',
                        _ => return None,
                    };
                    Some((at, key))
                })
                .collect()
        })
        .unwrap_or_default();
    let _raw = RawMode::new(!demo && std::env::var_os("NO_COLOR").is_none());
    if !demo && std::env::var_os("NO_COLOR").is_none() {
        print!("\x1b[?25l");
    }
    let (tx, rx) = std::sync::mpsc::channel();
    if std::env::var_os("RHEO_FRAMES").is_some() {
        // Scripted/test input is read before the first tick so piped keys are
        // deterministic rather than racing the reader thread.
        let mut scripted = Vec::new();
        let _ = std::io::stdin().read_to_end(&mut scripted);
        for byte in scripted {
            let _ = tx.send(byte);
        }
        drop(tx);
    } else {
        std::thread::spawn(move || {
            let mut byte = [0u8; 1];
            loop {
                match std::io::stdin().read(&mut byte) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if tx.send(byte[0]).is_err() {
                            break;
                        }
                    }
                }
            }
        });
    }

    let mut {state} = {state_ty} {
        width: {width},
        height: {height},
        walls: walls({width}, {height}),
        actor: ({start_x}, {start_y}),
        dir: (0, 0),
        collectibles: Vec::new(),
        sparse: Vec::new(),
        adversaries: Vec::new(),
        modes: Vec::new(),
        mode_window: 0,
        lives: START_LIVES,
        tick: 0,
        released: Vec::new(),
        wave: 0,
        wave_clock: 0,
        score: 0,
        over: false,
    };
    {state}.actor = nearest_free(&{state}, {state}.actor.0, {state}.actor.1);
    {spawn}(&mut {state});
    {place_adversaries}(&mut {state}, {adversary_count});
    apply_fixture(&mut {state});
    let mut frames = 0u32;
    let mut escape = 0u8;

    loop {
        for (at, key) in &key_script {
            if *at == frames {
                match *key {
                    b'w' => {state}.dir = (0, -1),
                    b's' => {state}.dir = (0, 1),
                    b'a' => {state}.dir = (-1, 0),
                    b'd' => {state}.dir = (1, 0),
                    _ => {}
                }
            }
        }
        loop {
            match rx.try_recv() {
                Ok(b'q') => return,
                Ok(0x1b) => escape = 1,
                Ok(b'[') if escape == 1 => escape = 2,
                Ok(b'A') if escape == 2 => {
                    escape = 0;
                    {state}.dir = (0, -1);
                }
                Ok(b'B') if escape == 2 => {
                    escape = 0;
                    {state}.dir = (0, 1);
                }
                Ok(b'C') if escape == 2 => {
                    escape = 0;
                    {state}.dir = (1, 0);
                }
                Ok(b'D') if escape == 2 => {
                    escape = 0;
                    {state}.dir = (-1, 0);
                }
                Ok(b'w') => {state}.dir = (0, -1),
                Ok(b's') => {state}.dir = (0, 1),
                Ok(b'a') => {state}.dir = (-1, 0),
                Ok(b'd') => {state}.dir = (1, 0),
                Ok(_) => escape = 0,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            }
        }
        {advance_clock}(&mut {state});
        {release_adversaries}(&mut {state});
        {advance_wave_clock}(&mut {state});
        {apply_wave_mode}(&mut {state});
        {move_actor}(&mut {state});
        {advance_adversaries}(&mut {state});
        {advance_window}(&mut {state});
        {resolve_contact}(&mut {state});
        {collect_at_actor}(&mut {state});
        {render}(&{state});
        frames += 1;
        if trace {
            let modes = {state}
                .modes
                .iter()
                .map(|mode| mode.to_string())
                .collect::<Vec<_>>()
                .join(",");
            let released = {state}
                .released
                .iter()
                .map(|value| value.to_string())
                .collect::<Vec<_>>()
                .join(",");
            let outside = if ENCLOSURE_LEFT >= 0 {
                {state}.adversaries.iter().any(|(x, y)| {
                    *x <= ENCLOSURE_LEFT
                        || *x >= ENCLOSURE_RIGHT
                        || *y <= ENCLOSURE_TOP
                        || *y >= ENCLOSURE_BOTTOM
                })
            } else {
                true
            };
            println!(
                "trace {{\"score\":{},\"over\":{},\"actor\":[{},{}],\"collectibles\":{},\"adversaries\":{},\"lives\":{},\"window\":{},\"modes\":[{}],\"wave\":{},\"released\":[{}],\"outside\":{}}}",
                {state}.score,
                {state}.over,
                {state}.actor.0,
                {state}.actor.1,
                {state}.collectibles.len() + {state}.sparse.len(),
                {state}.adversaries.len(),
                {state}.lives,
                {state}.mode_window,
                modes,
                {state}.wave,
                released,
                outside
            );
            let _ = std::io::stdout().flush();
        }
        if {state}.over {
            println!("game over: score {}", {state}.score);
            break;
        }
        if {goal_met}(&{state}) {
            println!("you win: score {}", {state}.score);
            break;
        }
        if frames >= frame_limit {
            if demo {
                println!("demo: {demo_frames} frames");
            }
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(tick_ms));
    }
}

struct RawMode {
    active: bool,
}

impl RawMode {
    fn new(active: bool) -> Self {
        if active {
            let _ = std::process::Command::new("stty")
                .args(["raw", "-echo"])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
        }
        Self { active }
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        if self.active {
            let _ = std::process::Command::new("stty")
                .arg("sane")
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
            print!("\x1b[?25h");
            let _ = std::io::stdout().flush();
        }
    }
}
