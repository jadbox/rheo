fn {render}({state}: &{state_ty}) {
    if let Ok(dir) = std::env::var("RHEO_VECTOR_DIR") {
        static FRAME: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let frame = FRAME.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let out_dir = std::path::PathBuf::from(dir);
        let _ = std::fs::create_dir_all(&out_dir);
        let cell = 24.0_f64;
        let margin = 18.0_f64;
        let header = 50.0_f64;
        let footer = 42.0_f64;
        let width = margin * 2.0 + {state}.width as f64 * cell;
        let height = header + margin * 2.0 + {state}.height as f64 * cell + footer;
        let origin_x = margin;
        let origin_y = header + margin;
        let cx = |x: i32| origin_x + (x as f64 + 0.5) * cell;
        let cy = |y: i32| origin_y + (y as f64 + 0.5) * cell;
        let mut svg = String::with_capacity(16384);
        svg.push_str(&format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{:.0}\" height=\"{:.0}\" viewBox=\"0 0 {:.0} {:.0}\">",
            width, height, width, height
        ));
        svg.push_str("<rect width=\"100%\" height=\"100%\" fill=\"#070712\"/>");
        svg.push_str("<defs><radialGradient id=\"wall\" cx=\"50%\" cy=\"50%\" r=\"70%\"><stop offset=\"0%\" stop-color=\"#2f55ff\"/><stop offset=\"100%\" stop-color=\"#1525a8\"/></radialGradient></defs>");
        for y in 0..{state}.height {
            for x in 0..{state}.width {
                if {state}.walls[(y * {state}.width + x) as usize] != 0 {
                    let px = origin_x + x as f64 * cell;
                    let py = origin_y + y as f64 * cell;
                    svg.push_str(&format!(
                        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"5\" fill=\"url(#wall)\"/>",
                        px + 1.2, py + 1.2, cell - 2.4, cell - 2.4
                    ));
                }
            }
        }
        for pellet in &{state}.pellets {
            let x = cx(pellet.0);
            let y = cy(pellet.1);
            let power = matches!(*pellet, (1, 3) | (26, 3) | (1, 23) | (26, 23));
            let radius = if power { 7.0 } else { 3.0 };
            if power {
                svg.push_str(&format!(
                    "<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"{:.2}\" fill=\"#ffe680\" opacity=\"0.22\"/>",
                    radius + 6.0
                ));
            }
            svg.push_str(&format!(
                "<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"{radius:.2}\" fill=\"#ffe7a8\"/>"
            ));
        }
        let px = cx({state}.player.0);
        let py = cy({state}.player.1);
        let radius = cell * 0.43;
        let heading = match {state}.dir {
            (1, 0) => 0.0_f64,
            (-1, 0) => 180.0,
            (0, -1) => 270.0,
            (0, 1) => 90.0,
            _ => 0.0,
        };
        let a1 = (heading - 30.0).to_radians();
        let a2 = (heading + 30.0).to_radians();
        svg.push_str(&format!(
            "<circle cx=\"{px:.2}\" cy=\"{py:.2}\" r=\"{radius:.2}\" fill=\"#ffdd00\"/>"
        ));
        svg.push_str(&format!(
            "<polygon points=\"{px:.2},{py:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"#070712\"/>",
            px + radius * a1.cos(),
            py + radius * a1.sin(),
            px + radius * a2.cos(),
            py + radius * a2.sin()
        ));
        let palette = ["#ff3131", "#ff9ad5", "#29d8ff", "#ffad4d"];
        for (index, ghost) in {state}.ghosts.iter().enumerate() {
            let gx = cx(ghost.0);
            let gy = cy(ghost.1);
            let w = cell * 0.82;
            let h = cell * 0.86;
            let left = gx - w / 2.0;
            let right = gx + w / 2.0;
            let top = gy - h / 2.0;
            let bottom = gy + h / 2.0;
            let body_top = top + h * 0.42;
            let color = palette[index % palette.len()];
            let d = format!(
                "M {left:.2} {body_top:.2} C {left:.2} {top:.2} {right:.2} {top:.2} {right:.2} {body_top:.2} L {right:.2} {bottom:.2} L {:.2} {:.2} L {:.2} {:.2} L {:.2} {:.2} L {:.2} {:.2} L {left:.2} {bottom:.2} Z",
                right - w * 0.2,
                bottom - h * 0.14,
                right - w * 0.4,
                bottom,
                right - w * 0.6,
                bottom - h * 0.14,
                right - w * 0.8,
                bottom
            );
            svg.push_str(&format!("<path d=\"{d}\" fill=\"{color}\"/>"));
            for eye in [-w * 0.22, w * 0.22] {
                let ex = gx + eye;
                let ey = gy - h * 0.12;
                svg.push_str(&format!(
                    "<circle cx=\"{ex:.2}\" cy=\"{ey:.2}\" r=\"{:.2}\" fill=\"#ffffff\"/>",
                    cell * 0.15
                ));
                svg.push_str(&format!(
                    "<circle cx=\"{:.2}\" cy=\"{ey:.2}\" r=\"{:.2}\" fill=\"#1b2a8f\"/>",
                    ex + eye.signum() * cell * 0.05,
                    cell * 0.075
                ));
            }
        }
        svg.push_str(&format!(
            "<text x=\"{margin:.1}\" y=\"32\" fill=\"#ffe45c\" font-family=\"monospace\" font-weight=\"700\" font-size=\"22\">SCORE {:04}</text>",
            {state}.score
        ));
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#8b90bb\" font-family=\"monospace\" font-size=\"12\" text-anchor=\"middle\">frame {frame:03} · arrows / wasd move · q quits</text>",
            width / 2.0,
            height - 18.0
        ));
        svg.push_str("</svg>");
        let _ = std::fs::write(out_dir.join(format!("frame-{frame:03}.svg")), svg);
        return;
    }
    let mut out = String::with_capacity(({state}.width * {state}.height) as usize * 24 + 128);
    out.push_str("\x1b[H");
    for y in 0..{state}.height {
        for x in 0..{state}.width {
            let at = (x, y);
            let (color, ch) = if {state}.walls[(y * {state}.width + x) as usize] != 0 {
                ("\x1b[38;2;33;33;246m", '#')
            } else if {state}.player == at {
                ("\x1b[1;38;2;255;220;0m", 'C')
            } else if let Some(index) = {state}.ghosts.iter().position(|ghost| *ghost == at) {
                let color = match index % 4 {
                    0 => "\x1b[38;2;255;0;0m",
                    1 => "\x1b[38;2;255;184;255m",
                    2 => "\x1b[38;2;0;255;255m",
                    _ => "\x1b[38;2;255;184;82m",
                };
                (color, 'M')
            } else if {state}.pellets.iter().any(|pellet| *pellet == at) {
                let power = matches!((x, y), (1, 3) | (26, 3) | (1, 23) | (26, 23));
                ("\x1b[38;2;255;255;180m", if power { 'o' } else { '.' })
            } else {
                ("\x1b[38;2;16;16;32m", ' ')
            };
            out.push_str(color);
            out.push(ch);
            out.push_str("\x1b[0m");
        }
        out.push('\n');
    }
    out.push_str(&format!(
        "\x1b[1;38;2;255;220;0mSCORE {:04} | {controls}\x1b[0m\n",
        {state}.score
    ));
    print!("{out}");
    let _ = std::io::stdout().flush();
}
