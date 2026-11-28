fn main() {
    let demo = std::env::var_os("{demo_var}").is_some();
    let _raw = RawMode::new(!demo);
    if !demo {
        print!("\x1b[?25l");
    }
    let (tx, rx) = std::sync::mpsc::channel();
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

    let mut game = {state_ty} {
        width: {width},
        height: {height},
        {body}: vec![({cx}, {cy}), ({cx} - 1, {cy})],
        dir: (1, 0),
        pending: (1, 0),
        {spawn}: (0, 0),
        seed: 0x9e37_79b9_7f4a_7c15,
        score: 0,
    };
    game.{spawn} = {spawn_fn}(&mut game.seed, game.width, game.height, &game.{body});
    let mut frames = 0u32;

    loop {
        loop {
            match rx.try_recv() {
                Ok(b'q') | Ok(0x1b) => return,
                Ok(key) => {
                    if let Some(next) = {delta}(key) {
                        if next.0 != -game.dir.0 || next.1 != -game.dir.1 {
                            game.pending = next;
                        }
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            }
        }
        game.dir = game.pending;
        let head = {step}(game.{body}[0], game.dir, game.width, game.height);
        let grows = head == game.{spawn};
        let tail = game.{body}[game.{body}.len() - 1];
        let hit = game.{body}[..game.{body}.len() - 1].contains(&head);
        if hit && !(head == tail && !grows) {
            {render}(&game);
            println!("game over: score {}", game.score);
            break;
        }
        {advance}(&mut game.{body}, head, grows);
        if grows {
            game.score += {score}(1);
            game.{spawn} = {spawn_fn}(&mut game.seed, game.width, game.height, &game.{body});
        }
        {render}(&game);
        frames += 1;
        if demo && frames >= {demo_frames} {
            println!("demo: {demo_frames} frames");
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
                .status();
        }
        Self { active }
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        if self.active {
            let _ = std::process::Command::new("stty").arg("sane").status();
            print!("\x1b[?25h");
            let _ = std::io::stdout().flush();
        }
    }
}
