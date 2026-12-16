//! Spatial forms: layout geometry as invariants, generated or declared.
//!
//! A spatial form states what must be true of the board (border, symmetry,
//! enclosure, portals, connected free cells, start cells) and produces one
//! concrete `Layout`. It is a layer below behavior forms: motion/templates read
//! the generated layout constants, never a canned level.
//!
//! Explicit input is honest and always available:
//! `level: #####|#@..#|#..E#|#####` (`@` actor, `E` adversary, `#` wall).
//! Generated forms are `pillar_maze` (generic grid walls) and `portal_maze`
//! (symmetric corridors, central gated enclosure, wrapping side portals).

use crate::directives;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpatialFormSpec {
    pub name: &'static str,
    pub obligations: &'static [&'static str],
}

pub static PILLAR_MAZE: SpatialFormSpec = SpatialFormSpec {
    name: "pillar_maze",
    obligations: &[
        "the border is wall",
        "the board is mirror-symmetric",
        "every free cell is reachable from the actor",
    ],
};

pub static PORTAL_MAZE: SpatialFormSpec = SpatialFormSpec {
    name: "portal_maze",
    obligations: &[
        "the border is wall except the portal row",
        "the board is mirror-symmetric",
        "a central enclosure has one gate",
        "portal cells wrap between the left and right edges",
        "every free cell is reachable from the actor",
    ],
};

pub static DECLARED_LEVEL: SpatialFormSpec = SpatialFormSpec {
    name: "declared_level",
    obligations: &[
        "the declared level matches the grid dimensions",
        "border walls are closed except declared portal rows",
        "the actor and adversaries start on free cells",
        "every free cell is reachable from the actor",
    ],
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct House {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub gate: Vec<(i32, i32)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub form: &'static str,
    pub width: u32,
    pub height: u32,
    /// Normalized rows with `#` for wall and `.` for free cells.
    pub rows: Vec<String>,
    pub actor_start: (i32, i32),
    pub ghost_starts: Vec<(i32, i32)>,
    pub special_cells: Vec<(i32, i32)>,
    pub portal_row: Option<i32>,
    pub symmetric: bool,
    pub house: Option<House>,
    pub obligations: Vec<String>,
}

impl Layout {
    pub fn is_free(&self, x: i32, y: i32) -> bool {
        x >= 0
            && y >= 0
            && x < self.width as i32
            && y < self.height as i32
            && self.rows[y as usize].as_bytes()[x as usize] != b'#'
    }
}

/// Choose and build the spatial form for a maze request.
pub fn plan_for(request: &str, width: u32, height: u32) -> Result<Layout, String> {
    let explicit_form = explicit_spatial(request)?;
    if let Some(level) = directives::clauses(request, "level:").pop() {
        if let Some(form) = explicit_form.as_deref()
            && form != "declared"
            && form != "declared_level"
        {
            return Err(format!(
                "conflicting spatial forms: `level:` declares a layout, `spatial: {form}` asks for another"
            ));
        }
        return declared_level(width, height, &level);
    }
    let form = match explicit_form.as_deref() {
        Some("portal" | "portal_maze" | "symmetric" | "arcade") => "portal_maze",
        Some("pillar" | "pillar_maze" | "grid" | "default") => "pillar_maze",
        Some("declared" | "declared_level") => {
            return Err("`declared` spatial form needs a `level:` clause".to_string());
        }
        Some(other) => return Err(format!("unsupported spatial form: `{other}`")),
        None => {
            let lower = directives::planning_text(request);
            let portal_cue = [
                "portal",
                "tunnel",
                "wrap",
                "symmetric",
                "ghost house",
                "arcade",
            ]
            .iter()
            .any(|cue| lower.contains(cue));
            if portal_cue {
                "portal_maze"
            } else {
                "pillar_maze"
            }
        }
    };
    match form {
        "portal_maze" => portal_maze(width, height),
        _ => pillar_maze(width, height),
    }
}

fn explicit_spatial(request: &str) -> Result<Option<String>, String> {
    let clauses = directives::clauses(request, "spatial:");
    let mut chosen: Option<String> = None;
    for clause in clauses {
        let token = clause
            .split(|ch: char| ch.is_whitespace() || ch == ';' || ch == ',')
            .find(|token| !token.is_empty())
            .ok_or("empty `spatial:` directive")?
            .to_ascii_lowercase();
        if let Some(previous) = &chosen
            && previous != &token
        {
            return Err(format!(
                "conflicting spatial forms: `{previous}` and `{token}`"
            ));
        }
        chosen = Some(token);
    }
    Ok(chosen)
}

pub fn pillar_maze(width: u32, height: u32) -> Result<Layout, String> {
    if width < 6 || height < 6 {
        return Err(format!(
            "spatial form `pillar_maze` needs a board at least 6x6; got {width}x{height}"
        ));
    }
    let w = width as i32;
    let h = height as i32;
    let mut rows: Vec<Vec<u8>> = vec![vec![b'.'; width as usize]; height as usize];
    for x in 0..w {
        rows[0][x as usize] = b'#';
        rows[(h - 1) as usize][x as usize] = b'#';
    }
    for y in 0..h {
        rows[y as usize][0] = b'#';
        rows[y as usize][(w - 1) as usize] = b'#';
    }
    let mut y = 3;
    while y < h - 3 {
        let mut x = 3;
        while x < w / 2 {
            for dx in 0..=1 {
                for dy in 0..=1 {
                    let wx = x + dx;
                    let wy = y + dy;
                    if wy < h - 1 && wx < w / 2 {
                        rows[wy as usize][wx as usize] = b'#';
                        rows[wy as usize][(w - 1 - wx) as usize] = b'#';
                    }
                }
            }
            x += 4;
        }
        y += 4;
    }
    let string_rows: Vec<String> = rows
        .iter()
        .map(|row| String::from_utf8(row.clone()).expect("ascii"))
        .collect();
    let actor_start = nearest_free(&string_rows, w / 2, h - 2)
        .ok_or("pillar_maze has no free cell for the actor")?;
    let mut ghost_starts = Vec::new();
    for index in 0..4 {
        let seed = nearest_free(&string_rows, w / 2, 2 + index * 3)
            .ok_or("pillar_maze has no free cell for an adversary")?;
        ghost_starts.push(seed);
    }
    let special_cells = special_cells_for(&string_rows, actor_start, &ghost_starts)
        .ok_or("pillar_maze has no free cell for a special collectible")?;
    let layout = Layout {
        form: PILLAR_MAZE.name,
        width,
        height,
        rows: string_rows,
        actor_start,
        ghost_starts,
        special_cells,
        portal_row: None,
        symmetric: true,
        house: None,
        obligations: PILLAR_MAZE
            .obligations
            .iter()
            .map(|text| (*text).to_string())
            .collect(),
    };
    validate(&layout)?;
    Ok(layout)
}

pub fn portal_maze(width: u32, height: u32) -> Result<Layout, String> {
    if width < 12 || height < 12 {
        return Err(format!(
            "spatial form `portal_maze` needs a board at least 12x12; got {width}x{height}"
        ));
    }
    let w = width as i32;
    let h = height as i32;
    let mut rows = vec![vec![b'.'; width as usize]; height as usize];
    for x in 0..w {
        rows[0][x as usize] = b'#';
        rows[(h - 1) as usize][x as usize] = b'#';
    }
    for y in 0..h {
        rows[y as usize][0] = b'#';
        rows[y as usize][(w - 1) as usize] = b'#';
    }
    // Mirror-symmetric 2x2 blocks leave multi-cell corridors.
    let mut y = 3;
    while y < h - 3 {
        let mut x = 3;
        while x < w / 2 {
            for dx in 0..=1 {
                for dy in 0..=1 {
                    let wx = x + dx;
                    let wy = y + dy;
                    if wy < h - 1 && wx < w / 2 {
                        rows[wy as usize][wx as usize] = b'#';
                        rows[wy as usize][(w - 1 - wx) as usize] = b'#';
                    }
                }
            }
            x += 4;
        }
        y += 4;
    }
    // Central enclosure with a single contiguous gate.
    let cx = w / 2;
    let top = ((h - 1) / 2 - 2).max(4);
    let bottom = ((h - 1) / 2 + 2).min(h - 4);
    let left = cx - 4;
    let right = cx + 3;
    let (left, right) = if left >= 2 && right <= w - 3 {
        (left, right)
    } else {
        (cx - 3, cx + 2)
    };
    for yy in (top - 1).max(1)..=(bottom + 1).min(h - 2) {
        for xx in (left - 1).max(1)..=(right + 1).min(w - 2) {
            rows[yy as usize][xx as usize] = b'.';
        }
    }
    for xx in left..=right {
        rows[top as usize][xx as usize] = b'#';
        rows[bottom as usize][xx as usize] = b'#';
    }
    for yy in top..=bottom {
        rows[yy as usize][left as usize] = b'#';
        rows[yy as usize][right as usize] = b'#';
    }
    let gate_width = if (right - left + 1) % 2 == 1 { 1 } else { 2 };
    let gate_start = (left + right + 1) / 2 - gate_width / 2;
    let gate: Vec<(i32, i32)> = (gate_start..gate_start + gate_width)
        .map(|x| (x, top))
        .collect();
    for (gx, gy) in &gate {
        rows[*gy as usize][*gx as usize] = b'.';
    }
    // Portal row stays outside the enclosure; carve the whole row open.
    let mut portal_y = h / 2;
    if (top..=bottom).contains(&portal_y) {
        portal_y = if bottom + 2 <= h - 3 {
            bottom + 2
        } else {
            top - 2
        };
    }
    if portal_y <= 0 || portal_y >= h - 1 {
        return Err("portal_maze cannot place a portal row on this board".to_string());
    }
    for x in 0..w {
        rows[portal_y as usize][x as usize] = b'.';
    }
    let actor_start = (cx, h - 2);
    rows[actor_start.1 as usize][actor_start.0 as usize] = b'.';
    let interior_y = (top + bottom) / 2;
    let mut sockets: Vec<(i32, i32)> = (left + 1..right)
        .map(|x| (x, interior_y))
        .collect();
    if sockets.len() < 4 {
        return Err(format!(
            "portal_maze enclosure holds {} adversary starts; needs 4",
            sockets.len()
        ));
    }
    sockets.sort_by_key(|(x, _)| ((*x - cx).abs(), *x));
    let mut ghost_starts: Vec<(i32, i32)> = sockets.into_iter().take(4).collect();
    ghost_starts.sort();
    let string_rows: Vec<String> = rows
        .iter()
        .map(|row| String::from_utf8(row.clone()).expect("ascii"))
        .collect();
    let special_cells = special_cells_for(&string_rows, actor_start, &ghost_starts)
        .ok_or("portal_maze has no free cell for a special collectible")?;
    let layout = Layout {
        form: PORTAL_MAZE.name,
        width,
        height,
        rows: string_rows,
        actor_start,
        ghost_starts,
        special_cells,
        portal_row: Some(portal_y),
        symmetric: true,
        house: Some(House {
            left,
            top,
            right,
            bottom,
            gate,
        }),
        obligations: PORTAL_MAZE
            .obligations
            .iter()
            .map(|text| (*text).to_string())
            .collect(),
    };
    validate(&layout)?;
    Ok(layout)
}

fn declared_level(width: u32, height: u32, spec: &str) -> Result<Layout, String> {
    let raw_rows: Vec<&str> = spec.split('|').collect();
    if raw_rows.len() != height as usize {
        return Err(format!(
            "declared level has {} rows; the plan is {height} high",
            raw_rows.len()
        ));
    }
    let mut rows = Vec::new();
    let mut actor_mark = None;
    let mut ghost_marks = Vec::new();
    let mut special_cells = Vec::new();
    for (y, row) in raw_rows.iter().enumerate() {
        let chars: Vec<char> = row.chars().collect();
        if chars.len() != width as usize {
            return Err(format!(
                "declared level row {} has {} cells; expected {width}",
                y + 1,
                chars.len()
            ));
        }
        let mut normalized = String::with_capacity(width as usize);
        for (x, ch) in chars.into_iter().enumerate() {
            let cell = if ch == '#' {
                '#'
            } else {
                if ch == '@' {
                    if actor_mark.is_some() {
                        return Err("declared level names more than one actor `@`".to_string());
                    }
                    actor_mark = Some((x as i32, y as i32));
                } else if ch == 'E' {
                    ghost_marks.push((x as i32, y as i32));
                } else if ch == 'o' || ch == 'O' {
                    special_cells.push((x as i32, y as i32));
                }
                '.'
            };
            normalized.push(cell);
        }
        rows.push(normalized);
    }
    if ghost_marks.len() > 4 {
        return Err(format!(
            "declared level names {} adversaries; the maze form supports 4",
            ghost_marks.len()
        ));
    }
    let w = width as i32;
    let h = height as i32;
    let actor_start = match actor_mark {
        Some(at) => at,
        None => nearest_free(&rows, w / 2, h - 2)
            .ok_or("declared level has no free cell for the actor")?,
    };
    let mut ghosts = ghost_marks;
    for index in 0..4 {
        if ghosts.len() >= 4 {
            break;
        }
        let seed = (w / 2, 2 + index * 3);
        if let Some(at) = nearest_free(&rows, seed.0, seed.1)
            && !ghosts.contains(&at)
            && at != actor_start
        {
            ghosts.push(at);
        } else if let Some(at) = nearest_unoccupied(&rows, seed.0, seed.1, &ghosts, actor_start) {
            ghosts.push(at);
        }
    }
    if ghosts.len() < 4 {
        return Err("declared level has fewer than four free cells for actor and adversaries".to_string());
    }
    let portal_rows: Vec<i32> = (1..h - 1)
        .filter(|y| {
            rows[*y as usize].as_bytes()[0] != b'#'
                && rows[*y as usize].as_bytes()[(w - 1) as usize] != b'#'
        })
        .collect();
    if portal_rows.len() > 1 {
        return Err(format!(
            "declared level opens {} border rows; at most one portal row is declared",
            portal_rows.len()
        ));
    }
    let portal_row = portal_rows.first().copied();
    for y in 0..h {
        let row = rows[y as usize].as_bytes();
        let portal = Some(y) == portal_row;
        if !portal && (row[0] != b'#' || row[(w - 1) as usize] != b'#') {
            return Err(format!(
                "declared level border row {y} is open outside a portal row"
            ));
        }
    }
    let symmetric = rows
        .iter()
        .all(|row| row.as_bytes().iter().eq(row.as_bytes().iter().rev()));
    let mut obligations: Vec<String> = DECLARED_LEVEL
        .obligations
        .iter()
        .map(|text| (*text).to_string())
        .collect();
    if portal_row.is_some() {
        obligations.push("portal cells wrap between the left and right edges".to_string());
    }
    let layout = Layout {
        form: DECLARED_LEVEL.name,
        width,
        height,
        rows,
        actor_start,
        ghost_starts: ghosts,
        special_cells,
        portal_row,
        symmetric,
        house: None,
        obligations,
    };
    validate(&layout)?;
    Ok(layout)
}

fn special_cells_for(
    rows: &[String],
    actor: (i32, i32),
    ghosts: &[(i32, i32)],
) -> Option<Vec<(i32, i32)>> {
    let width = rows.first().map(|row| row.len() as i32)?;
    let height = rows.len() as i32;
    let mut cells: Vec<(i32, i32)> = Vec::new();
    for candidate in [
        (2, 2),
        (width - 3, 2),
        (2, height - 3),
        (width - 3, height - 3),
    ] {
        if candidate.0 > 0
            && candidate.1 > 0
            && candidate.0 < width - 1
            && candidate.1 < height - 1
            && rows[candidate.1 as usize].as_bytes()[candidate.0 as usize] != b'#'
            && candidate != actor
            && !ghosts.contains(&candidate)
            && !cells.contains(&candidate)
        {
            cells.push(candidate);
        }
    }
    while cells.len() < 4 {
        let mut found = None;
        for y in 0..height {
            for x in 0..width {
                let at = (x, y);
                if rows[y as usize].as_bytes()[x as usize] != b'#'
                    && at != actor
                    && !ghosts.contains(&at)
                    && !cells.contains(&at)
                {
                    found = Some(at);
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        cells.push(found?);
    }
    Some(cells)
}

fn nearest_unoccupied(
    rows: &[String],
    x: i32,
    y: i32,
    taken: &[(i32, i32)],
    actor: (i32, i32),
) -> Option<(i32, i32)> {
    let height = rows.len() as i32;
    let width = rows.first().map(|row| row.len() as i32).unwrap_or(0);
    let mut best = None;
    let mut best_distance = i32::MAX;
    for cy in 0..height {
        for cx in 0..width {
            let at = (cx, cy);
            if rows[cy as usize].as_bytes()[cx as usize] != b'#'
                && at != actor
                && !taken.contains(&at)
            {
                let distance = (cx - x).abs() + (cy - y).abs();
                if distance < best_distance {
                    best_distance = distance;
                    best = Some(at);
                }
            }
        }
    }
    best
}

fn nearest_free(rows: &[String], x: i32, y: i32) -> Option<(i32, i32)> {
    let height = rows.len() as i32;
    let width = rows.first().map(|row| row.len() as i32).unwrap_or(0);
    let mut best = None;
    let mut best_distance = i32::MAX;
    for cy in 0..height {
        for cx in 0..width {
            if rows[cy as usize].as_bytes()[cx as usize] != b'#' {
                let distance = (cx - x).abs() + (cy - y).abs();
                if distance < best_distance {
                    best_distance = distance;
                    best = Some((cx, cy));
                }
            }
        }
    }
    best
}

/// Check the invariants shared by every layout plus form-specific geometry.
pub fn validate(layout: &Layout) -> Result<(), String> {
    let w = layout.width as i32;
    let h = layout.height as i32;
    if layout.rows.len() != layout.height as usize
        || layout.rows.iter().any(|row| row.len() != layout.width as usize)
    {
        return Err(format!(
            "spatial form `{}`: layout shape does not match {}x{}",
            layout.form, layout.width, layout.height
        ));
    }
    if !layout.is_free(layout.actor_start.0, layout.actor_start.1) {
        return Err(format!(
            "spatial form `{}`: actor start is not a free cell",
            layout.form
        ));
    }
    if layout.ghost_starts.is_empty()
        || layout
            .ghost_starts
            .iter()
            .any(|(x, y)| !layout.is_free(*x, *y))
    {
        return Err(format!(
            "spatial form `{}`: an adversary start is not a free cell",
            layout.form
        ));
    }
    if layout
        .special_cells
        .iter()
        .any(|(x, y)| !layout.is_free(*x, *y))
        || layout
            .special_cells
            .iter()
            .enumerate()
            .any(|(index, cell)| layout.special_cells[..index].contains(cell))
    {
        return Err(format!(
            "spatial form `{}`: a special collectible is not on a unique free cell",
            layout.form
        ));
    }
    if layout.symmetric {
        let mirrored = layout
            .rows
            .iter()
            .all(|row| row.as_bytes().iter().eq(row.as_bytes().iter().rev()));
        if !mirrored {
            return Err(format!(
                "spatial form `{}`: layout is not mirror-symmetric",
                layout.form
            ));
        }
    }
    if let Some(portal) = layout.portal_row {
        if portal <= 0 || portal >= h - 1 {
            return Err(format!(
                "spatial form `{}`: portal row {portal} is on the border",
                layout.form
            ));
        }
        if !layout.is_free(0, portal) || !layout.is_free(w - 1, portal) {
            return Err(format!(
                "spatial form `{}`: portal row {portal} is not open at both edges",
                layout.form
            ));
        }
        for y in 0..h {
            if y == portal {
                continue;
            }
            if layout.is_free(0, y) || layout.is_free(w - 1, y) {
                return Err(format!(
                    "spatial form `{}`: side border row {y} is open outside the portal",
                    layout.form
                ));
            }
        }
    } else {
        for y in 0..h {
            if layout.is_free(0, y) || layout.is_free(w - 1, y) {
                return Err(format!(
                    "spatial form `{}`: side border row {y} is open",
                    layout.form
                ));
            }
        }
    }
    for x in 0..w {
        if layout.is_free(x, 0) || layout.is_free(x, h - 1) {
            return Err(format!(
                "spatial form `{}`: top or bottom border is open",
                layout.form
            ));
        }
    }
    if let Some(house) = &layout.house {
        if house.gate.is_empty() {
            return Err(format!(
                "spatial form `{}`: central enclosure has no gate",
                layout.form
            ));
        }
        for y in house.top..=house.bottom {
            for x in house.left..=house.right {
                let edge = x == house.left
                    || x == house.right
                    || y == house.top
                    || y == house.bottom;
                let gate = house.gate.contains(&(x, y));
                let wall = layout.rows[y as usize].as_bytes()[x as usize] == b'#';
                if edge && !gate && !wall {
                    return Err(format!(
                        "spatial form `{}`: enclosure edge at ({x},{y}) is open",
                        layout.form
                    ));
                }
            }
        }
    }
    let free: usize = layout
        .rows
        .iter()
        .flat_map(|row| row.bytes())
        .filter(|byte| *byte != b'#')
        .count();
    let mut seen = vec![false; (layout.width * layout.height) as usize];
    let mut queue = VecDeque::new();
    let start = layout.actor_start;
    queue.push_back(start);
    seen[(start.1 * w + start.0) as usize] = true;
    let mut reached = 1usize;
    while let Some((x, y)) = queue.pop_front() {
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let mut nx = x + dx;
            let ny = y + dy;
            if ny < 0 || ny >= h {
                continue;
            }
            if nx < 0 || nx >= w {
                if layout.portal_row == Some(ny) {
                    nx = (nx + w) % w;
                } else {
                    continue;
                }
            }
            if layout.is_free(nx, ny) {
                let index = (ny * w + nx) as usize;
                if !seen[index] {
                    seen[index] = true;
                    reached += 1;
                    queue.push_back((nx, ny));
                }
            }
        }
    }
    if reached != free {
        return Err(format!(
            "spatial form `{}`: {} free cells are unreachable from the actor",
            layout.form,
            free - reached
        ));
    }
    Ok(())
}

/// Rust source for the generated program's layout constants.
pub fn layout_source(layout: &Layout) -> String {
    let rows = layout
        .rows
        .iter()
        .map(|row| format!("    \"{row}\","))
        .collect::<Vec<_>>()
        .join("\n");
    let ghosts = layout
        .ghost_starts
        .iter()
        .map(|(x, y)| format!("({x}, {y})"))
        .collect::<Vec<_>>()
        .join(", ");
    let power = layout
        .special_cells
        .iter()
        .map(|(x, y)| format!("({x}, {y})"))
        .collect::<Vec<_>>()
        .join(", ");
    let obligations = layout
        .obligations
        .iter()
        .map(|text| format!("// - {text}"))
        .collect::<Vec<_>>()
        .join("\n");
    let house = layout
        .house
        .as_ref()
        .map(|house| (house.left, house.top, house.right, house.bottom))
        .unwrap_or((-1, -1, -1, -1));
    format!(
        "// Spatial form: {}\n{obligations}\nconst LAYOUT: [&str; {}] = [\n{rows}\n];\nconst ACTOR_START: (i32, i32) = ({}, {});\nconst GHOST_STARTS: [(i32, i32); 4] = [{ghosts}];\nconst SPECIAL_CELLS: &[(i32, i32)] = &[{power}];\nconst PORTAL_ROW: i32 = {};\nconst LAYOUT_SYMMETRIC: bool = {};\nconst HOUSE_LEFT: i32 = {};\nconst HOUSE_TOP: i32 = {};\nconst HOUSE_RIGHT: i32 = {};\nconst HOUSE_BOTTOM: i32 = {};",
        layout.form,
        layout.rows.len(),
        layout.actor_start.0,
        layout.actor_start.1,
        layout.portal_row.unwrap_or(-1),
        layout.symmetric,
        house.0,
        house.1,
        house.2,
        house.3,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pillar_maze_is_closed_symmetric_and_connected() {
        let layout = pillar_maze(20, 20).expect("pillar");
        assert_eq!(layout.form, "pillar_maze");
        assert_eq!(layout.portal_row, None);
        assert!(layout.symmetric);
        assert!(validate(&layout).is_ok());
        assert!(layout.is_free(layout.actor_start.0, layout.actor_start.1));
    }

    #[test]
    fn portal_maze_has_symmetry_portals_and_a_gated_house() {
        let layout = portal_maze(28, 31).expect("portal");
        assert_eq!(layout.form, "portal_maze");
        let portal = layout.portal_row.expect("portal");
        assert!(layout.is_free(0, portal));
        assert!(layout.is_free(27, portal));
        assert!(layout.house.is_some());
        assert!(layout.symmetric);
        assert!(validate(&layout).is_ok());
        let house = layout.house.as_ref().expect("house");
        assert!(house.gate.iter().all(|cell| layout.is_free(cell.0, cell.1)));
        assert!(layout
            .ghost_starts
            .iter()
            .all(|(x, y)| *x > house.left && *x < house.right && *y > house.top && *y < house.bottom));
    }

    #[test]
    fn portal_form_is_selected_by_structure_and_refuses_small_boards() {
        let layout = plan_for("a 20x20 maze with tunnels and ghosts", 20, 20).expect("portal");
        assert_eq!(layout.form, "portal_maze");
        assert_eq!(
            plan_for("a 20x20 maze with ghosts", 20, 20)
                .expect("pillar")
                .form,
            "pillar_maze"
        );
        let error = plan_for("a 8x8 maze with tunnels", 8, 8).expect_err("small");
        assert!(error.contains("needs a board at least 12x12"), "{error}");
    }

    #[test]
    fn declared_level_reads_markers_and_refuses_shape_mismatch() {
        let request = "a 6x4 maze with ghosts level: ######|#@...#|#.#.E#|######";
        let layout = plan_for(request, 6, 4).expect("declared");
        assert_eq!(layout.form, "declared_level");
        assert_eq!(layout.actor_start, (1, 1));
        assert!(layout.ghost_starts.contains(&(4, 2)));
        let error = plan_for("a 6x4 maze level: ###|#.#|###", 6, 4).expect_err("rows");
        assert!(error.contains("has 3 rows"), "{error}");
        let error = plan_for("a 4x3 maze level: ####|#..#|####", 4, 3).expect_err("free cells");
        assert!(error.contains("fewer than four free cells"), "{error}");
    }

    #[test]
    fn layout_source_exports_the_constants_templates_consume() {
        let layout = portal_maze(20, 20).expect("portal");
        let source = layout_source(&layout);
        assert!(source.contains("const LAYOUT: [&str; 20]"));
        assert!(source.contains("const GHOST_STARTS: [(i32, i32); 4]"));
        assert!(source.contains("const PORTAL_ROW: i32 = 13;"));
        assert!(source.contains("const LAYOUT_SYMMETRIC: bool = true;"));
        assert!(source.contains("const SPECIAL_CELLS: &[(i32, i32)] = &["));
        assert!(source.contains("// Spatial form: portal_maze"));
    }
}
