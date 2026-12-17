const ACTOR_SHAPE: u8 = {actor_shape};
const ADVERSARY_SHAPE: u8 = {adversary_shape};
const COLLECTIBLE_SHAPE: u8 = {collectible_shape};
const WALL_SHAPE: u8 = {wall_shape};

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
                draw_shape(&mut svg, WALL_SHAPE, cx(x), cy(y), cell, "{wall_fill}", None);
            }
        }
    }
    for pellet in {state}.collectibles.iter().chain({state}.sparse.iter()) {
        draw_shape(&mut svg, COLLECTIBLE_SHAPE, cx(pellet.0), cy(pellet.1), cell, "{collectible_fill}", None);
    }
    for adversary in &{state}.adversaries {
        draw_shape(&mut svg, ADVERSARY_SHAPE, cx(adversary.0), cy(adversary.1), cell, "{adversary_fill}", None);
    }
    draw_shape(&mut svg, ACTOR_SHAPE, cx({state}.actor.0), cy({state}.actor.1), cell, "{actor_fill}", Some({state}.dir));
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

fn draw_shape(
    svg: &mut String,
    shape: u8,
    x: f64,
    y: f64,
    cell: f64,
    fill: &str,
    dir: Option<(i32, i32)>,
) {
    let r = cell * 0.42;
    match shape {
        0 => svg.push_str(&format!(
            "<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"{r:.2}\" fill=\"{fill}\"/>"
        )),
        1 => svg.push_str(&format!(
            "<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"{:.2}\" fill=\"{fill}\"/>",
            cell * 0.14
        )),
        2 => svg.push_str(&format!(
            "<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"{r:.2}\" fill=\"none\" stroke=\"{fill}\" stroke-width=\"{:.2}\"/>",
            cell * 0.12
        )),
        3 => svg.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{fill}\"/>",
            x - r,
            y - r,
            r * 2.0,
            r * 2.0
        )),
        4 => svg.push_str(&format!(
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.2}\" fill=\"{fill}\"/>",
            x - cell * 0.45,
            y - cell * 0.45,
            cell * 0.9,
            cell * 0.9,
            cell * 0.18
        )),
        5 => svg.push_str(&format!(
            "<polygon points=\"{x:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"{fill}\"/>",
            y - r,
            x - r,
            y + r,
            x + r,
            y + r
        )),
        6 => svg.push_str(&format!(
            "<polygon points=\"{x:.2},{:.2} {:.2},{y:.2} {x:.2},{:.2} {:.2},{y:.2}\" fill=\"{fill}\"/>",
            y - r,
            x + r,
            y + r,
            x - r
        )),
        7 => {
            let left = x - r;
            let right = x + r;
            let top = y - r;
            let bottom = y + r;
            let shoulder = top + (bottom - top) * 0.42;
            svg.push_str(&format!(
                "<path d=\"M {left:.2} {shoulder:.2} C {left:.2} {top:.2} {right:.2} {top:.2} {right:.2} {shoulder:.2} L {right:.2} {bottom:.2} L {:.2} {:.2} L {:.2} {:.2} L {:.2} {:.2} L {:.2} {:.2} L {left:.2} {bottom:.2} Z\" fill=\"{fill}\"/>",
                right - r * 0.45,
                bottom - cell * 0.05,
                x,
                bottom,
                left + r * 0.45,
                bottom - cell * 0.05,
                left + r * 0.2,
                bottom
            ));
            for eye in [-r * 0.45, r * 0.45] {
                svg.push_str(&format!(
                    "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"#ffffff\"/>",
                    x + eye,
                    y - r * 0.15,
                    cell * 0.15
                ));
            }
        }
        8 => {
            let (dx, dy) = dir.unwrap_or((1, 0));
            let heading = match (dx.signum(), dy.signum()) {
                (0, -1) => 270.0_f64,
                (1, 0) => 0.0,
                (0, 1) => 90.0,
                (-1, 0) => 180.0,
                _ => 0.0,
            };
            let a1 = (heading - 32.0).to_radians();
            let a2 = (heading + 32.0).to_radians();
            svg.push_str(&format!(
                "<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"{r:.2}\" fill=\"{fill}\"/>"
            ));
            svg.push_str(&format!(
                "<polygon points=\"{x:.2},{y:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"{bg_fill}\"/>",
                x + r * a1.cos(),
                y + r * a1.sin(),
                x + r * a2.cos(),
                y + r * a2.sin()
            ));
        }
        _ => {}
    }
}
