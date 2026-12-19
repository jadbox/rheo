fn main() {
    let demo = std::env::var_os("{demo_var}").is_some();
    let frame_limit = std::env::var("RHEO_FRAMES")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(if demo { {demo_frames} } else { u32::MAX });
    let trace = std::env::var_os("RHEO_TRACE").is_some();
    let _raw = RawMode::new(!demo && std::env::var_os("NO_COLOR").is_none());
    if !demo && std::env::var_os("NO_COLOR").is_none() {
        print!("\x1b[?25l");
    }
    let (tx, rx) = std::sync::mpsc::channel();
    if std::env::var_os("RHEO_FRAMES").is_some() {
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
        paddle_x: 0,
        paddle_w: 4,
        ball: (0, 0),
        dir: (0, 0),
        bricks: Vec::new(),
        score: 0,
        won: false,
        over: false,
    };
    {spawn}(&mut {state});
    {bricks_fill}(&mut {state});
    let mut frames = 0u32;
    let mut escape = 0u8;

    loop {
        loop {
            match rx.try_recv() {
                Ok(b'q') => return,
                Ok(0x1b) => escape = 1,
                Ok(b'[') if escape == 1 => escape = 2,
                Ok(b'A') if escape == 2 => {
                    escape = 0;
                }
                Ok(b'D') if escape == 2 => {
                    escape = 0;
                    {paddle_move}(&mut {state}, -1);
                }
                Ok(b'C') if escape == 2 => {
                    escape = 0;
                    {paddle_move}(&mut {state}, 1);
                }
                Ok(b'a') => {paddle_move}(&mut {state}, -1),
                Ok(b'd') => {paddle_move}(&mut {state}, 1),
                Ok(_) => escape = 0,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            }
        }
        {step}(&mut {state});
        {collide}(&mut {state});
        {render}(&{state});
        frames += 1;
        if trace {
            println!(
                "trace {{\"score\":{},\"over\":{}}}",
                {state}.score,
                {state}.over
            );
            let _ = std::io::stdout().flush();
        }
        if {state}.won {
            println!("you win: score {}", {state}.score);
            break;
        }
        if {state}.over {
            println!("game over: score {}", {state}.score);
            break;
        }
        if frames >= frame_limit {
            if demo {
                println!("demo: {demo_frames} frames");
            }
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis({tick_ms}));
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
