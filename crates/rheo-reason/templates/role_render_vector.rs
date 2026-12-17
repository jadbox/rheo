fn {render}({state}: &{state_ty}) {
    static FRAME: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let frame = FRAME.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let out_dir = std::env::var("RHEO_VECTOR_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from(".rheo/frames"));
    let _ = std::fs::create_dir_all(&out_dir);
    let cell = 24.0_f64;
    let margin = 18.0_f64;
    let header = 50.0_f64;
    let footer = 34.0_f64;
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
    svg.push_str(&format!("<rect width=\"100%\" height=\"100%\" fill=\"{bg_fill}\"/>"));
    for y in 0..{state}.height {
        for x in 0..{state}.width {
            if {state}.walls[(y * {state}.width + x) as usize] != 0 {
                draw_asset(&mut svg, "wall", "", cx(x), cy(y), cell, "{wall_fill}");
            }
        }
    }
    for pellet in {state}.collectibles.iter() {
        draw_asset(&mut svg, "collectible", "", cx(pellet.0), cy(pellet.1), cell, "{collectible_fill}");
    }
    for pellet in {state}.sparse.iter() {
        draw_asset(&mut svg, "collectible", "special", cx(pellet.0), cy(pellet.1), cell, "{collectible_fill}");
    }
    for (index, adversary) in {state}.adversaries.iter().enumerate() {
        let mode = {state}.modes.get(index).copied().unwrap_or(MODE_PURSUE);
        let mode_state = mode_state(mode);
        draw_asset(&mut svg, "adversary", mode_state, cx(adversary.0), cy(adversary.1), cell, "{adversary_fill}");
    }
    let actor_state = match {state}.dir {
        (0, -1) => "up",
        (0, 1) => "down",
        (-1, 0) => "left",
        (1, 0) => "right",
        _ => "",
    };
    draw_asset(&mut svg, "actor", actor_state, cx({state}.actor.0), cy({state}.actor.1), cell, "{actor_fill}");
    svg.push_str(&format!(
        "<text x=\"{margin:.1}\" y=\"32\" fill=\"{actor_fill}\" font-family=\"monospace\" font-weight=\"700\" font-size=\"22\">SCORE {:04}</text>",
        {state}.score
    ));
    svg.push_str(&format!(
        "<text x=\"{mid:.1}\" y=\"{bottom:.1}\" fill=\"#8b90bb\" font-family=\"monospace\" font-size=\"12\" text-anchor=\"middle\">frame {frame:03} · {controls}</text>",
        mid = width / 2.0,
        bottom = height - 16.0
    ));
    svg.push_str("</svg>");
    let _ = std::fs::write(out_dir.join(format!("frame-{frame:03}.svg")), svg);
}
