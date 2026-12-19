//! Spatial forms: layout geometry composed from small invariant-bearing forms.
//!
//! Each small form applies one transformation or checks one invariant:
//! boundary closure, mirror axis, periodic obstacle lattice, central gated
//! enclosure, portal edge, start anchors, and connectivity. A composition
//! names a set of these forms and the solver applies them by stage, then
//! validates every form independently. Adding a grid size or wall style is a
//! parameter/composition change, not a new generator branch.
//!
//! Explicit input remains first-class:
//! `level: #####|#@..#|#..E#|#####` (`@` actor, `E` adversary, `o` sparse
//! pickup, `#` wall, `|` row separator).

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
        "periodic obstacle blocks leave multi-cell corridors",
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

/// Periodic obstacle blocks placed symmetrically around the vertical axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lattice {
    pub block_w: u32,
    pub block_h: u32,
    pub pitch_x: u32,
    pub pitch_y: u32,
    pub offset_x: u32,
    pub offset_y: u32,
}

impl Default for Lattice {
    fn default() -> Self {
        Self {
            block_w: 2,
            block_h: 2,
            pitch_x: 4,
            pitch_y: 4,
            offset_x: 3,
            offset_y: 3,
        }
    }
}

/// Central chamber size in cells from the board center.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Enclosure {
    pub half_width: u32,
    pub half_height: u32,
}

impl Default for Enclosure {
    fn default() -> Self {
        Self {
            half_width: 4,
            half_height: 2,
        }
    }
}

/// Reflection axis for the mirror form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Vertical,
    Horizontal,
}

/// Small composable spatial forms. Each can be solved and checked alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpatialAtom {
    ClosedBoundary,
    MirrorAxis(Axis),
    WallLattice(Lattice),
    CentralEnclosure(Enclosure),
    PortalEdge,
    StartAnchors,
    ConnectedFree,
}

impl SpatialAtom {
    pub fn name(self) -> &'static str {
        match self {
            Self::ClosedBoundary => "closed_boundary",
            Self::MirrorAxis(_) => "mirror_axis",
            Self::WallLattice(_) => "wall_lattice",
            Self::CentralEnclosure(_) => "central_enclosure",
            Self::PortalEdge => "portal_edge",
            Self::StartAnchors => "start_anchors",
            Self::ConnectedFree => "connected_free",
        }
    }

    pub fn obligation(self) -> &'static str {
        match self {
            Self::ClosedBoundary => "the border is wall outside portal rows",
            Self::MirrorAxis(_) => "the board is mirror-symmetric",
            Self::WallLattice(_) => "periodic obstacle blocks leave multi-cell corridors",
            Self::CentralEnclosure(_) => "a central enclosure has one gate",
            Self::PortalEdge => {
                "portal cells wrap between the left and right edges"
            }
            Self::StartAnchors => "the actor and adversaries start on free cells",
            Self::ConnectedFree => "every free cell is reachable from the actor",
        }
    }

    fn stage(self) -> u8 {
        match self {
            Self::ClosedBoundary => 0,
            Self::WallLattice(_) => 1,
            Self::CentralEnclosure(_) => 2,
            Self::PortalEdge => 3,
            Self::StartAnchors => 4,
            Self::MirrorAxis(_) | Self::ConnectedFree => 5,
        }
    }
}

/// A named composition of atomic spatial forms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpatialComposition {
    pub name: &'static str,
    pub atoms: Vec<SpatialAtom>,
}

pub fn pillar_composition() -> SpatialComposition {
    SpatialComposition {
        name: PILLAR_MAZE.name,
        atoms: vec![
            SpatialAtom::ClosedBoundary,
            SpatialAtom::WallLattice(Lattice::default()),
            SpatialAtom::MirrorAxis(Axis::Vertical),
            SpatialAtom::ConnectedFree,
            SpatialAtom::StartAnchors,
        ],
    }
}

pub fn portal_composition() -> SpatialComposition {
    SpatialComposition {
        name: PORTAL_MAZE.name,
        atoms: vec![
            SpatialAtom::ClosedBoundary,
            SpatialAtom::WallLattice(Lattice::default()),
            SpatialAtom::CentralEnclosure(Enclosure::default()),
            SpatialAtom::PortalEdge,
            SpatialAtom::MirrorAxis(Axis::Vertical),
            SpatialAtom::ConnectedFree,
            SpatialAtom::StartAnchors,
        ],
    }
}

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
    pub atoms: Vec<SpatialAtom>,
    pub width: u32,
    pub height: u32,
    /// Normalized rows with `#` for wall and `.` for free cells.
    pub rows: Vec<String>,
    pub actor_start: (i32, i32),
    pub adversary_starts: Vec<(i32, i32)>,
    pub sparse_cells: Vec<(i32, i32)>,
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

    pub fn form_names(&self) -> Vec<&'static str> {
        self.atoms.iter().map(|atom| atom.name()).collect()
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
    solve(width, height, &pillar_composition())
}

pub fn portal_maze(width: u32, height: u32) -> Result<Layout, String> {
    solve(width, height, &portal_composition())
}

/// Solve a spatial composition for any board size and parameters.
pub fn solve(
    width: u32,
    height: u32,
    composition: &SpatialComposition,
) -> Result<Layout, String> {
    let needed = required_board(composition);
    if width < needed.0 || height < needed.1 {
        return Err(format!(
            "spatial form `{}` needs a board at least {}x{}; got {width}x{height}",
            composition.name, needed.0, needed.1
        ));
    }
    let w = width as i32;
    let h = height as i32;
    let mut rows = vec![vec![b'.'; width as usize]; height as usize];
    let mut ordered = composition.atoms.clone();
    ordered.sort_by_key(|atom| atom.stage());
    let mut portal_row = None;
    let mut house = None;
    for atom in &ordered {
        match atom {
            SpatialAtom::ClosedBoundary => apply_boundary(&mut rows, w, h),
            SpatialAtom::WallLattice(lattice) => apply_lattice(&mut rows, w, h, *lattice)?,
            SpatialAtom::CentralEnclosure(enclosure) => {
                let placed = place_enclosure(&mut rows, w, h, *enclosure)?;
                house = Some(placed);
            }
            SpatialAtom::PortalEdge => {
                portal_row = Some(place_portal(&mut rows, w, h, house.as_ref())?);
            }
            SpatialAtom::StartAnchors => {}
            SpatialAtom::MirrorAxis(_) | SpatialAtom::ConnectedFree => {}
        }
    }
    let string_rows: Vec<String> = rows
        .iter()
        .map(|row| String::from_utf8(row.clone()).expect("ascii"))
        .collect();
    let (actor_start, adversary_starts) = if let Some(house) = &house {
        anchors_in_house(&string_rows, w, h, house)?
    } else {
        anchors_in_arena(&string_rows, w, h)?
    };
    let sparse_cells = sparse_cells_for(&string_rows, actor_start, &adversary_starts)
        .ok_or_else(|| format!("spatial form `{}` has no free cell for a special pickup", composition.name))?;
    let symmetric = rows_are_symmetric(&string_rows, Axis::Vertical);
    let obligations: Vec<String> = composition
        .atoms
        .iter()
        .map(|atom| atom.obligation().to_string())
        .collect();
    let layout = Layout {
        form: composition.name,
        atoms: composition.atoms.clone(),
        width,
        height,
        rows: string_rows,
        actor_start,
        adversary_starts,
        sparse_cells,
        portal_row,
        symmetric,
        house,
        obligations,
    };
    validate(&layout)?;
    Ok(layout)
}

fn required_board(composition: &SpatialComposition) -> (u32, u32) {
    let mut min_w = 6;
    let mut min_h = 6;
    for atom in &composition.atoms {
        match atom {
            SpatialAtom::CentralEnclosure(enclosure) => {
                min_w = min_w.max(enclosure.half_width * 2 + 4);
                min_h = min_h.max(enclosure.half_height * 2 + 8);
            }
            SpatialAtom::WallLattice(lattice) => {
                min_w = min_w.max(lattice.offset_x + lattice.pitch_x + lattice.block_w);
                min_h = min_h.max(lattice.offset_y + lattice.pitch_y + lattice.block_h);
            }
            SpatialAtom::PortalEdge => {
                min_w = min_w.max(6);
                min_h = min_h.max(6);
            }
            _ => {}
        }
    }
    (min_w, min_h)
}

fn apply_boundary(rows: &mut [Vec<u8>], w: i32, h: i32) {
    for x in 0..w {
        rows[0][x as usize] = b'#';
        rows[(h - 1) as usize][x as usize] = b'#';
    }
    for y in 0..h {
        rows[y as usize][0] = b'#';
        rows[y as usize][(w - 1) as usize] = b'#';
    }
}

fn apply_lattice(
    rows: &mut [Vec<u8>],
    w: i32,
    h: i32,
    lattice: Lattice,
) -> Result<(), String> {
    if lattice.block_w == 0
        || lattice.block_h == 0
        || lattice.pitch_x < lattice.block_w
        || lattice.pitch_y < lattice.block_h
    {
        return Err("wall_lattice needs positive blocks and pitches at least the block size".to_string());
    }
    let mut y = lattice.offset_y as i32;
    while y < h - 1 {
        let mut x = lattice.offset_x as i32;
        while x < w / 2 {
            for dy in 0..lattice.block_h as i32 {
                for dx in 0..lattice.block_w as i32 {
                    let wx = x + dx;
                    let wy = y + dy;
                    if wy < h - 1 && wx < w / 2 && wx >= 1 {
                        rows[wy as usize][wx as usize] = b'#';
                        rows[wy as usize][(w - 1 - wx) as usize] = b'#';
                    }
                }
            }
            x += lattice.pitch_x as i32;
        }
        y += lattice.pitch_y as i32;
    }
    Ok(())
}

fn enclosure_house(
    w: i32,
    h: i32,
    enclosure: Enclosure,
) -> Result<House, String> {
    let cx = w / 2;
    let mid = (h - 1) / 2;
    let half_w = enclosure.half_width as i32;
    let half_h = enclosure.half_height as i32;
    // An odd-width board has a central column; keep the enclosure symmetric
    // about that column rather than straddling it like an even-width board.
    let left = if w % 2 == 0 {
        cx - half_w
    } else {
        cx - half_w + 1
    };
    let right = cx + half_w - 1;
    let top = mid - half_h;
    let bottom = mid + half_h;
    if left < 2 || right > w - 3 || top < 2 || bottom > h - 3 {
        return Err("central_enclosure does not fit its board".to_string());
    }
    let box_width = right - left + 1;
    let gate_width = if box_width % 2 == 1 { 1 } else { 2 };
    let gate_start = (left + right + 1) / 2 - gate_width / 2;
    let gate = (gate_start..gate_start + gate_width)
        .map(|x| (x, top))
        .collect();
    Ok(House {
        left,
        top,
        right,
        bottom,
        gate,
    })
}

fn place_enclosure(
    rows: &mut [Vec<u8>],
    w: i32,
    h: i32,
    enclosure: Enclosure,
) -> Result<House, String> {
    let house = enclosure_house(w, h, enclosure)?;
    for y in (house.top - 1).max(1)..=(house.bottom + 1).min(h - 2) {
        for x in (house.left - 1).max(1)..=(house.right + 1).min(w - 2) {
            rows[y as usize][x as usize] = b'.';
        }
    }
    for x in house.left..=house.right {
        rows[house.top as usize][x as usize] = b'#';
        rows[house.bottom as usize][x as usize] = b'#';
    }
    for y in house.top..=house.bottom {
        rows[y as usize][house.left as usize] = b'#';
        rows[y as usize][house.right as usize] = b'#';
    }
    for (x, y) in &house.gate {
        rows[*y as usize][*x as usize] = b'.';
    }
    Ok(house)
}

fn place_portal(
    rows: &mut [Vec<u8>],
    w: i32,
    h: i32,
    house: Option<&House>,
) -> Result<i32, String> {
    let mut portal_y = h / 2;
    if let Some(house) = house
        && (house.top..=house.bottom).contains(&portal_y)
    {
        portal_y = if house.bottom + 2 <= h - 3 {
            house.bottom + 2
        } else {
            house.top - 2
        };
    }
    if portal_y <= 0 || portal_y >= h - 1 {
        return Err("portal_edge cannot place a portal row on this board".to_string());
    }
    for x in 0..w {
        rows[portal_y as usize][x as usize] = b'.';
    }
    Ok(portal_y)
}

type Anchors = ((i32, i32), Vec<(i32, i32)>);

fn anchors_in_house(
    rows: &[String],
    w: i32,
    h: i32,
    house: &House,
) -> Result<Anchors, String> {
    let actor = (w / 2, h - 2);
    let mut sockets: Vec<(i32, i32)> = (house.left + 1..house.right)
        .map(|x| (x, (house.top + house.bottom) / 2))
        .collect();
    if sockets.len() < 4 {
        return Err(format!(
            "central_enclosure holds {} adversary starts; needs 4",
            sockets.len()
        ));
    }
    sockets.sort_by_key(|(x, _)| ((*x - w / 2).abs(), *x));
    let mut adversary_starts: Vec<(i32, i32)> = sockets.into_iter().take(4).collect();
    adversary_starts.sort();
    let actor = nearest_free(rows, actor.0, actor.1)
        .ok_or("spatial form has no free cell for the actor")?;
    Ok((actor, adversary_starts))
}

fn anchors_in_arena(
    rows: &[String],
    w: i32,
    h: i32,
) -> Result<Anchors, String> {
    let actor = nearest_free(rows, w / 2, h - 2)
        .ok_or("spatial form has no free cell for the actor")?;
    let mut adversary_starts = Vec::new();
    for index in 0..4 {
        let seed = nearest_free(rows, w / 2, 2 + index * 3)
            .ok_or("spatial form has no free cell for an adversary")?;
        adversary_starts.push(seed);
    }
    Ok((actor, adversary_starts))
}

fn rows_are_symmetric(rows: &[String], axis: Axis) -> bool {
    match axis {
        Axis::Vertical => rows
            .iter()
            .all(|row| row.as_bytes().iter().eq(row.as_bytes().iter().rev())),
        Axis::Horizontal => rows
            .iter()
            .zip(rows.iter().rev())
            .all(|(top, bottom)| top == bottom),
    }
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
    let mut sparse_cells = Vec::new();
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
                    sparse_cells.push((x as i32, y as i32));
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
        if let Some(at) = nearest_unoccupied(&rows, seed.0, seed.1, &ghosts, actor_start) {
            ghosts.push(at);
        }
    }
    if ghosts.len() < 4 {
        return Err(
            "declared level has fewer than four free cells for actor and adversaries".to_string(),
        );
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
    let symmetric = rows_are_symmetric(&rows, Axis::Vertical);
    let mut atoms = vec![
        SpatialAtom::ClosedBoundary,
        SpatialAtom::StartAnchors,
        SpatialAtom::ConnectedFree,
    ];
    if portal_row.is_some() {
        atoms.insert(1, SpatialAtom::PortalEdge);
    }
    if symmetric {
        atoms.push(SpatialAtom::MirrorAxis(Axis::Vertical));
    }
    if rows_are_symmetric(&rows, Axis::Horizontal) {
        atoms.push(SpatialAtom::MirrorAxis(Axis::Horizontal));
    }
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
        atoms,
        width,
        height,
        rows,
        actor_start,
        adversary_starts: ghosts,
        sparse_cells,
        portal_row,
        symmetric,
        house: None,
        obligations,
    };
    validate(&layout)?;
    Ok(layout)
}

fn sparse_cells_for(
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

/// Check every form stored on the layout, each independently.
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
    if layout.symmetric != rows_are_symmetric(&layout.rows, Axis::Vertical) {
        return Err(format!(
            "spatial form `{}`: symmetry flag disagrees with the layout",
            layout.form
        ));
    }
    for atom in &layout.atoms {
        validate_atom(layout, *atom)?;
    }
    if let Some(portal) = layout.portal_row
        && (portal <= 0 || portal >= h - 1)
    {
        return Err(format!(
            "spatial form `{}`: portal row {portal} is on the border",
            layout.form
        ));
    }
    if layout.portal_row.is_none() {
        for y in 0..h {
            if layout.is_free(0, y) || layout.is_free(w - 1, y) {
                return Err(format!(
                    "spatial form `{}`: side border row {y} is open",
                    layout.form
                ));
            }
        }
    }
    Ok(())
}

/// Check one atomic form against a layout without consulting the generator.
pub fn validate_atom(layout: &Layout, atom: SpatialAtom) -> Result<(), String> {
    let w = layout.width as i32;
    let h = layout.height as i32;
    match atom {
        SpatialAtom::ClosedBoundary => {
            for x in 0..w {
                if layout.is_free(x, 0) || layout.is_free(x, h - 1) {
                    return Err(format!(
                        "spatial form `{}`: top or bottom border is open",
                        layout.form
                    ));
                }
            }
            for y in 0..h {
                if layout.portal_row == Some(y) {
                    continue;
                }
                if layout.is_free(0, y) || layout.is_free(w - 1, y) {
                    return Err(format!(
                        "spatial form `{}`: side border row {y} is open",
                        layout.form
                    ));
                }
            }
        }
        SpatialAtom::MirrorAxis(axis) => {
            if !rows_are_symmetric(&layout.rows, axis) {
                return Err(format!(
                    "spatial form `{}`: layout is not mirror-symmetric on {axis:?}",
                    layout.form
                ));
            }
        }
        SpatialAtom::WallLattice(lattice) => {
            for y in 3..h - 1 {
                for x in 1..w / 2 {
                    if layout.portal_row == Some(y) || inside_house_moat(layout, x, y) {
                        continue;
                    }
                    let wx = x as u32;
                    let wy = y as u32;
                    let expected = in_lattice(wx, wy, lattice);
                    let wall = layout.rows[y as usize].as_bytes()[x as usize] == b'#';
                    if expected != wall {
                        return Err(format!(
                            "spatial form `{}`: lattice cell ({x},{y}) disagrees with the pattern",
                            layout.form
                        ));
                    }
                    let mx = w - 1 - x;
                    let mirrored_wall =
                        layout.rows[y as usize].as_bytes()[mx as usize] == b'#';
                    if wall != mirrored_wall {
                        return Err(format!(
                            "spatial form `{}`: lattice block is not mirrored at ({x},{y})",
                            layout.form
                        ));
                    }
                }
            }
        }
        SpatialAtom::CentralEnclosure(enclosure) => {
            let Some(house) = &layout.house else {
                return Err(format!(
                    "spatial form `{}`: central enclosure is missing",
                    layout.form
                ));
            };
            let expected = enclosure_house(w, h, enclosure)?;
            if house.left != expected.left
                || house.top != expected.top
                || house.right != expected.right
                || house.bottom != expected.bottom
            {
                return Err(format!(
                    "spatial form `{}`: enclosure bounds do not match its form",
                    layout.form
                ));
            }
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
                    if !edge && wall {
                        return Err(format!(
                            "spatial form `{}`: enclosure interior at ({x},{y}) is wall",
                            layout.form
                        ));
                    }
                    if gate && wall {
                        return Err(format!(
                            "spatial form `{}`: enclosure gate at ({x},{y}) is closed",
                            layout.form
                        ));
                    }
                }
            }
        }
        SpatialAtom::PortalEdge => {
            let Some(portal) = layout.portal_row else {
                return Err(format!(
                    "spatial form `{}`: portal row is missing",
                    layout.form
                ));
            };
            if !layout.is_free(0, portal) || !layout.is_free(w - 1, portal) {
                return Err(format!(
                    "spatial form `{}`: portal row {portal} is not open at both edges",
                    layout.form
                ));
            }
            for x in 0..w {
                if !layout.is_free(x, portal) {
                    return Err(format!(
                        "spatial form `{}`: portal row {portal} is blocked at x={x}",
                        layout.form
                    ));
                }
            }
        }
        SpatialAtom::StartAnchors => {
            if !layout.is_free(layout.actor_start.0, layout.actor_start.1) {
                return Err(format!(
                    "spatial form `{}`: actor start is not a free cell",
                    layout.form
                ));
            }
            if layout.adversary_starts.is_empty()
                || layout
                    .adversary_starts
                    .iter()
                    .any(|(x, y)| !layout.is_free(*x, *y))
            {
                return Err(format!(
                    "spatial form `{}`: an adversary start is not a free cell",
                    layout.form
                ));
            }
            if let Some(house) = &layout.house
                && layout.adversary_starts.iter().any(|(x, y)| {
                    *x <= house.left
                        || *x >= house.right
                        || *y <= house.top
                        || *y >= house.bottom
                })
            {
                return Err(format!(
                    "spatial form `{}`: an adversary starts outside its enclosure",
                    layout.form
                ));
            }
            if layout
                .sparse_cells
                .iter()
                .any(|(x, y)| !layout.is_free(*x, *y))
                || layout
                    .sparse_cells
                    .iter()
                    .enumerate()
                    .any(|(index, cell)| layout.sparse_cells[..index].contains(cell))
            {
                return Err(format!(
                    "spatial form `{}`: a special cell is not unique and free",
                    layout.form
                ));
            }
        }
        SpatialAtom::ConnectedFree => {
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
        }
    }
    Ok(())
}

fn in_lattice(x: u32, y: u32, lattice: Lattice) -> bool {
    if x < lattice.offset_x || y < lattice.offset_y {
        return false;
    }
    let rx = (x - lattice.offset_x) % lattice.pitch_x;
    let ry = (y - lattice.offset_y) % lattice.pitch_y;
    rx < lattice.block_w && ry < lattice.block_h
}

fn inside_house_moat(layout: &Layout, x: i32, y: i32) -> bool {
    layout.house.as_ref().is_some_and(|house| {
        x >= house.left - 1
            && x <= house.right + 1
            && y >= house.top - 1
            && y <= house.bottom + 1
    })
}

/// Rust source for the generated program's layout constants.
pub fn layout_source(layout: &Layout) -> String {
    layout_source_with(layout, |_| true)
}

/// Layout constants referenced by the emitted program body. A constant never
/// named by a template is not exported, so a minimal surface carries no dead
/// geometry.
pub fn layout_source_used(layout: &Layout, body: &str) -> String {
    layout_source_with(layout, |symbol| body.contains(symbol))
}

fn layout_source_with(layout: &Layout, used: impl Fn(&str) -> bool) -> String {
    let rows = layout
        .rows
        .iter()
        .map(|row| format!("    \"{row}\","))
        .collect::<Vec<_>>()
        .join("\n");
    let ghosts = layout
        .adversary_starts
        .iter()
        .map(|(x, y)| format!("({x}, {y})"))
        .collect::<Vec<_>>()
        .join(", ");
    let power = layout
        .sparse_cells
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
    let mut source = format!(
        "// Spatial form: {}\n// Spatial atoms: {}\n{obligations}",
        layout.form,
        layout.form_names().join(" + "),
    );
    if used("LAYOUT") {
        source.push_str(&format!(
            "\nconst LAYOUT: [&str; {}] = [\n{rows}\n];",
            layout.rows.len()
        ));
    }
    if used("ACTOR_START") {
        source.push_str(&format!(
            "\nconst ACTOR_START: (i32, i32) = ({}, {});",
            layout.actor_start.0, layout.actor_start.1
        ));
    }
    if used("ADVERSARY_STARTS") {
        source.push_str(&format!(
            "\nconst ADVERSARY_STARTS: [(i32, i32); 4] = [{ghosts}];"
        ));
    }
    if used("SPARSE_CELLS") {
        source.push_str(&format!(
            "\nconst SPARSE_CELLS: &[(i32, i32)] = &[{power}];"
        ));
    }
    if used("PORTAL_ROW") {
        source.push_str(&format!(
            "\nconst PORTAL_ROW: i32 = {};",
            layout.portal_row.unwrap_or(-1)
        ));
    }
    if used("LAYOUT_SYMMETRIC") {
        source.push_str(&format!(
            "\n#[cfg(test)]\nconst LAYOUT_SYMMETRIC: bool = {};",
            layout.symmetric
        ));
    }
    if used("ENCLOSURE_LEFT") {
        source.push_str(&format!("\nconst ENCLOSURE_LEFT: i32 = {};", house.0));
    }
    if used("ENCLOSURE_TOP") {
        source.push_str(&format!("\nconst ENCLOSURE_TOP: i32 = {};", house.1));
    }
    if used("ENCLOSURE_RIGHT") {
        source.push_str(&format!("\nconst ENCLOSURE_RIGHT: i32 = {};", house.2));
    }
    if used("ENCLOSURE_BOTTOM") {
        source.push_str(&format!("\nconst ENCLOSURE_BOTTOM: i32 = {};", house.3));
    }
    source
}

/// Infer a spatial composition from example layouts.
///
/// The inducer searches the same small forms the solver uses: boundary/portal
/// consistency, reflection axes shared by all examples, a central enclosure
/// (size inferred), and a periodic lattice (parameters inferred by search).
/// Every inferred atom is then checked on every training example through the
/// independent validators. Mixed evidence is a named refusal, never a guess.
pub fn induce(examples: &[Vec<String>]) -> Result<SpatialComposition, String> {
    if examples.is_empty() {
        return Err("spatial induction needs at least one example layout".to_string());
    }
    let normalized: Vec<Vec<String>> = examples
        .iter()
        .enumerate()
        .map(|(index, rows)| normalize_example(rows, index))
        .collect::<Result<_, _>>()?;
    let dims: Vec<(i32, i32)> = normalized
        .iter()
        .map(|rows| (rows[0].len() as i32, rows.len() as i32))
        .collect();
    // Boundary and portal consistency.
    let mut portal_examples = 0usize;
    for (rows, (w, h)) in normalized.iter().zip(&dims) {
        for x in 0..*w {
            if rows[0].as_bytes()[x as usize] != b'#'
                || rows[(h - 1) as usize].as_bytes()[x as usize] != b'#'
            {
                return Err(format!(
                    "spatial induction: example {rows:?} does not share a closed top/bottom boundary"
                ));
            }
        }
        let mut portals = Vec::new();
        for y in 1..h - 1 {
            let left = rows[y as usize].as_bytes()[0] != b'#';
            let right = rows[y as usize].as_bytes()[(w - 1) as usize] != b'#';
            if left != right {
                return Err(format!(
                    "spatial induction: example border row {y} opens one side only"
                ));
            }
            if left && right {
                portals.push(y);
            }
        }
        if portals.len() > 1 {
            return Err(format!(
                "spatial induction: example opens {} portal rows; at most one is modelable",
                portals.len()
            ));
        }
        if portals.len() == 1 {
            portal_examples += 1;
        }
    }
    let portal = if portal_examples == 0 {
        false
    } else if portal_examples == normalized.len() {
        true
    } else {
        return Err(format!(
            "spatial induction: examples disagree on the portal row ({portal_examples}/{} have one)",
            normalized.len()
        ));
    };
    // Shared reflection axes.
    let axes: Vec<Axis> = [Axis::Vertical, Axis::Horizontal]
        .into_iter()
        .filter(|axis| {
            normalized
                .iter()
                .all(|rows| rows_are_symmetric(rows, *axis))
        })
        .collect();
    // Enclosure: any candidate matching every example; mixed presence refuses.
    let enclosure = induce_enclosure(&normalized, &dims)?;
    // Lattice parameters: search a bounded simple parameter space and require
    // an exact match on every interior cell outside portal/enclosure zones.
    let interior_has_walls = normalized.iter().zip(&dims).any(|(rows, (w, h))| {
        let house = enclosure.and_then(|value| enclosure_house(*w, *h, value).ok());
        has_unmodeled_wall(rows, *w, *h, portal, house.as_ref())
    });
    let lattice = if interior_has_walls {
        let found = search_lattice(&normalized, &dims, portal, enclosure);
        Some(found.ok_or_else(|| {
            "spatial induction: no common wall lattice matches every example".to_string()
        })?)
    } else {
        None
    };
    let connected = normalized
        .iter()
        .zip(&dims)
        .all(|(rows, (w, h))| connected_example(rows, *w, *h, portal));
    let mut atoms = vec![SpatialAtom::ClosedBoundary];
    if let Some(lattice) = lattice {
        atoms.push(SpatialAtom::WallLattice(lattice));
    }
    if let Some(enclosure) = enclosure {
        atoms.push(SpatialAtom::CentralEnclosure(enclosure));
    }
    if portal {
        atoms.push(SpatialAtom::PortalEdge);
    }
    for axis in axes {
        atoms.push(SpatialAtom::MirrorAxis(axis));
    }
    if connected {
        atoms.push(SpatialAtom::ConnectedFree);
    }
    atoms.push(SpatialAtom::StartAnchors);
    let composition = SpatialComposition {
        name: "induced_spatial",
        atoms,
    };
    for (index, (rows, (w, h))) in normalized.iter().zip(&dims).enumerate() {
        validate_example(rows, *w, *h, &composition).map_err(|reason| {
            format!("spatial induction: learned form fails example {index}: {reason}")
        })?;
    }
    Ok(composition)
}

fn normalize_example(rows: &[String], index: usize) -> Result<Vec<String>, String> {
    if rows.is_empty() {
        return Err(format!("spatial induction: example {index} has no rows"));
    }
    let width = rows[0].len();
    if width == 0 || rows.iter().any(|row| row.len() != width) {
        return Err(format!(
            "spatial induction: example {index} is not a rectangular grid"
        ));
    }
    Ok(rows
        .iter()
        .map(|row| {
            row.chars()
                .map(|ch| if ch == '#' { '#' } else { '.' })
                .collect()
        })
        .collect())
}

fn example_matches_enclosure(
    rows: &[String],
    w: i32,
    h: i32,
    enclosure: Enclosure,
) -> bool {
    let Ok(house) = enclosure_house(w, h, enclosure) else {
        return false;
    };
    for y in house.top..=house.bottom {
        for x in house.left..=house.right {
            let edge = x == house.left
                || x == house.right
                || y == house.top
                || y == house.bottom;
            let gate = house.gate.contains(&(x, y));
            let wall = rows[y as usize].as_bytes()[x as usize] == b'#';
            if edge && !gate && !wall {
                return false;
            }
            if gate && wall {
                return false;
            }
            if !edge && wall {
                return false;
            }
        }
    }
    true
}

fn induce_enclosure(
    examples: &[Vec<String>],
    dims: &[(i32, i32)],
) -> Result<Option<Enclosure>, String> {
    let mut any_candidate_per_example = vec![false; examples.len()];
    let mut common = Vec::new();
    for half_width in 1..=8u32 {
        for half_height in 1..=6u32 {
            let enclosure = Enclosure {
                half_width,
                half_height,
            };
            let mut all = true;
            for (index, ((rows, (w, h)), matched)) in examples
                .iter()
                .zip(dims)
                .zip(any_candidate_per_example.iter_mut())
                .enumerate()
            {
                let fits = example_matches_enclosure(rows, *w, *h, enclosure);
                if fits {
                    *matched = true;
                } else {
                    all = false;
                }
                if index == usize::MAX {
                    unreachable!();
                }
            }
            if all {
                common.push(enclosure);
            }
        }
    }
    if common.is_empty() {
        if any_candidate_per_example.iter().any(|found| *found)
            && !any_candidate_per_example.iter().all(|found| *found)
        {
            return Err(
                "spatial induction: examples disagree on whether they have a central enclosure"
                    .to_string(),
            );
        }
        return Ok(None);
    }
    common.sort_by_key(|enclosure| (enclosure.half_width, enclosure.half_height));
    Ok(common.into_iter().next())
}

fn has_unmodeled_wall(
    rows: &[String],
    w: i32,
    h: i32,
    portal: bool,
    house: Option<&House>,
) -> bool {
    let portal_row = if portal { find_portal_row(rows, w, h) } else { None };
    for y in 1..h - 1 {
        if Some(y) == portal_row {
            continue;
        }
        for x in 1..w - 1 {
            if house.is_some_and(|house| {
                x >= house.left - 1
                    && x <= house.right + 1
                    && y >= house.top - 1
                    && y <= house.bottom + 1
            }) {
                continue;
            }
            if rows[y as usize].as_bytes()[x as usize] == b'#' {
                return true;
            }
        }
    }
    false
}

fn find_portal_row(rows: &[String], w: i32, h: i32) -> Option<i32> {
    (1..h - 1).find(|y| {
        rows[*y as usize].as_bytes()[0] != b'#'
            && rows[*y as usize].as_bytes()[(w - 1) as usize] != b'#'
    })
}

fn search_lattice(
    examples: &[Vec<String>],
    dims: &[(i32, i32)],
    portal: bool,
    enclosure: Option<Enclosure>,
) -> Option<Lattice> {
    for block_w in 1..=3u32 {
        for block_h in 1..=3u32 {
            for pitch_x in block_w..=6u32 {
                for pitch_y in block_h..=6u32 {
                    for offset_x in 1..=4u32 {
                        for offset_y in 1..=4u32 {
                            let candidate = Lattice {
                                block_w,
                                block_h,
                                pitch_x,
                                pitch_y,
                                offset_x,
                                offset_y,
                            };
                            let mut saw_wall = false;
                            let all_match = examples
                                .iter()
                                .zip(dims)
                                .all(|(rows, (w, h))| {
                                    let house = enclosure.and_then(|value| {
                                        enclosure_house(*w, *h, value).ok()
                                    });
                                    let portal_row = if portal {
                                        find_portal_row(rows, *w, *h)
                                    } else {
                                        None
                                    };
                                    let matched = lattice_matches(
                                        rows,
                                        *w,
                                        *h,
                                        candidate,
                                        portal_row,
                                        house.as_ref(),
                                    );
                                    if matched
                                        && lattice_has_wall(
                                            *w,
                                            *h,
                                            candidate,
                                            portal_row,
                                            house.as_ref(),
                                        )
                                    {
                                        saw_wall = true;
                                    }
                                    matched
                                });
                            if all_match && saw_wall {
                                return Some(candidate);
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

fn lattice_matches(
    rows: &[String],
    w: i32,
    h: i32,
    lattice: Lattice,
    portal_row: Option<i32>,
    house: Option<&House>,
) -> bool {
    for y in 1..h - 1 {
        if Some(y) == portal_row || house.is_some_and(|house| {
            y >= house.top - 1 && y <= house.bottom + 1
        }) {
            continue;
        }
        for x in 1..w - 1 {
            if house.is_some_and(|house| {
                x >= house.left - 1 && x <= house.right + 1
            }) {
                continue;
            }
            let expected = expected_lattice_cell(x, y, w, lattice);
            let wall = rows[y as usize].as_bytes()[x as usize] == b'#';
            if expected != wall {
                return false;
            }
        }
    }
    true
}

fn lattice_has_wall(
    w: i32,
    h: i32,
    lattice: Lattice,
    portal_row: Option<i32>,
    house: Option<&House>,
) -> bool {
    for y in 1..h - 1 {
        if Some(y) == portal_row || house.is_some_and(|house| {
            y >= house.top - 1 && y <= house.bottom + 1
        }) {
            continue;
        }
        for x in 1..w - 1 {
            if house.is_some_and(|house| {
                x >= house.left - 1 && x <= house.right + 1
            }) {
                continue;
            }
            if expected_lattice_cell(x, y, w, lattice) {
                return true;
            }
        }
    }
    false
}

fn expected_lattice_cell(x: i32, y: i32, w: i32, lattice: Lattice) -> bool {
    if w % 2 == 1 && x == w / 2 {
        return false;
    }
    let mx = if x < w / 2 { x } else { w - 1 - x };
    mx > 0 && in_lattice(mx as u32, y as u32, lattice)
}

fn connected_example(rows: &[String], w: i32, h: i32, portal: bool) -> bool {
    let portal_row = if portal { find_portal_row(rows, w, h) } else { None };
    let free: usize = rows
        .iter()
        .flat_map(|row| row.bytes())
        .filter(|byte| *byte != b'#')
        .count();
    let Some(start) = rows.iter().enumerate().find_map(|(y, row)| {
        row.bytes()
            .position(|byte| byte != b'#')
            .map(|x| (x as i32, y as i32))
    }) else {
        return true;
    };
    let mut seen = vec![false; (w * h) as usize];
    let mut queue = VecDeque::new();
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
                if portal_row == Some(ny) {
                    nx = (nx + w) % w;
                } else {
                    continue;
                }
            }
            if rows[ny as usize].as_bytes()[nx as usize] != b'#' {
                let index = (ny * w + nx) as usize;
                if !seen[index] {
                    seen[index] = true;
                    reached += 1;
                    queue.push_back((nx, ny));
                }
            }
        }
    }
    reached == free
}

fn validate_example(
    rows: &[String],
    w: i32,
    h: i32,
    composition: &SpatialComposition,
) -> Result<(), String> {
    let portal_row = if composition
        .atoms
        .iter()
        .any(|atom| matches!(atom, SpatialAtom::PortalEdge))
    {
        find_portal_row(rows, w, h)
    } else {
        None
    };
    let enclosure = composition.atoms.iter().find_map(|atom| match atom {
        SpatialAtom::CentralEnclosure(enclosure) => Some(*enclosure),
        _ => None,
    });
    let house = match enclosure {
        Some(enclosure) => Some(enclosure_house(w, h, enclosure)?),
        None => None,
    };
    let (actor_start, adversary_starts) = if let Some(house) = &house {
        anchors_in_house(rows, w, h, house)?
    } else {
        anchors_in_arena(rows, w, h)?
    };
    let sparse_cells = sparse_cells_for(rows, actor_start, &adversary_starts)
        .ok_or("no free special cells")?;
    let layout = Layout {
        form: composition.name,
        atoms: composition.atoms.clone(),
        width: w as u32,
        height: h as u32,
        rows: rows.to_vec(),
        actor_start,
        adversary_starts,
        sparse_cells,
        portal_row,
        symmetric: rows_are_symmetric(rows, Axis::Vertical),
        house,
        obligations: composition
            .atoms
            .iter()
            .map(|atom| atom.obligation().to_string())
            .collect(),
    };
    validate(&layout)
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
        assert!(layout.adversary_starts.iter().all(|(x, y)| *x > house.left
            && *x < house.right
            && *y > house.top
            && *y < house.bottom));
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
        assert!(layout.adversary_starts.contains(&(4, 2)));
        let error = plan_for("a 6x4 maze level: ###|#.#|###", 6, 4).expect_err("rows");
        assert!(error.contains("has 3 rows"), "{error}");
        let error =
            plan_for("a 4x3 maze level: ####|#..#|####", 4, 3).expect_err("free cells");
        assert!(error.contains("fewer than four free cells"), "{error}");
    }

    #[test]
    fn layout_source_exports_the_constants_templates_consume() {
        let layout = portal_maze(20, 20).expect("portal");
        let source = layout_source(&layout);
        assert!(source.contains("const LAYOUT: [&str; 20]"));
        assert!(source.contains("const ADVERSARY_STARTS: [(i32, i32); 4]"));
        assert!(source.contains("const PORTAL_ROW: i32 = 13;"));
        assert!(source.contains("const LAYOUT_SYMMETRIC: bool = true;"));
        assert!(source.contains("const SPARSE_CELLS: &[(i32, i32)] = &["));
        assert!(source.contains("// Spatial form: portal_maze"));
        assert!(source.contains("// Spatial atoms: closed_boundary + wall_lattice"));
    }

    #[test]
    fn pillar_maze_solves_small_boards_too() {
        let layout = pillar_maze(10, 10).expect("10x10 pillar");
        assert!(validate(&layout).is_ok());
        assert!(layout.is_free(layout.actor_start.0, layout.actor_start.1));
    }

    #[test]
    fn portal_maze_solves_odd_boards_without_losing_the_last_lattice_row() {
        let layout = portal_maze(19, 21).expect("19x21 portal");
        assert!(layout.symmetric, "{:?}", layout.rows);
        assert!(validate(&layout).is_ok());
        assert!(layout.portal_row.is_some());
    }

    #[test]
    fn layout_source_used_exports_only_named_constants() {
        let layout = portal_maze(20, 20).expect("portal");
        let source = layout_source_used(&layout, "const use LAYOUT and PORTAL_ROW only");
        assert!(source.contains("const LAYOUT: [&str; 20]"));
        assert!(source.contains("const PORTAL_ROW: i32 = 13;"));
        assert!(!source.contains("ADVERSARY_STARTS"));
        assert!(!source.contains("SPARSE_CELLS"));
        assert!(!source.contains("ENCLOSURE_LEFT"));
    }

    #[test]
    fn atoms_compose_generically_for_a_new_style_without_a_new_branch() {
        let composition = SpatialComposition {
            name: "striped_court",
            atoms: vec![
                SpatialAtom::ClosedBoundary,
                SpatialAtom::WallLattice(Lattice {
                    block_w: 1,
                    block_h: 3,
                    pitch_x: 5,
                    pitch_y: 6,
                    offset_x: 2,
                    offset_y: 2,
                }),
                SpatialAtom::MirrorAxis(Axis::Vertical),
                SpatialAtom::ConnectedFree,
                SpatialAtom::StartAnchors,
            ],
        };
        let layout = solve(25, 25, &composition).expect("solved");
        assert_eq!(layout.form, "striped_court");
        assert_eq!(
            layout.form_names(),
            [
                "closed_boundary",
                "wall_lattice",
                "mirror_axis",
                "connected_free",
                "start_anchors"
            ]
        );
        assert!(validate(&layout).is_ok());
    }

    #[test]
    fn induction_learns_portal_and_pillar_compositions_from_examples() {
        let p20 = portal_maze(20, 20).expect("portal 20").rows;
        let p28 = portal_maze(28, 31).expect("portal 31").rows;
        let learned = induce(&[p20, p28]).expect("induce portal");
        let names = learned.atoms.iter().map(|atom| atom.name()).collect::<Vec<_>>();
        assert!(names.contains(&"central_enclosure"), "{names:?}");
        assert!(names.contains(&"portal_edge"), "{names:?}");
        assert!(names.contains(&"wall_lattice"), "{names:?}");
        assert!(names.contains(&"mirror_axis"), "{names:?}");
        assert!(names.contains(&"connected_free"), "{names:?}");
        let generated = solve(24, 24, &learned).expect("solve learned 24x24");
        assert!(validate(&generated).is_ok());
        assert!(generated.house.is_some());
        assert!(generated.portal_row.is_some());

        let pillar = pillar_maze(20, 20).expect("pillar").rows;
        let learned_pillar = induce(&[pillar]).expect("induce pillar");
        assert!(!learned_pillar
            .atoms
            .iter()
            .any(|atom| matches!(atom, SpatialAtom::PortalEdge)));
        assert!(!learned_pillar
            .atoms
            .iter()
            .any(|atom| matches!(atom, SpatialAtom::CentralEnclosure(_))));
        assert!(learned_pillar
            .atoms
            .iter()
            .any(|atom| matches!(atom, SpatialAtom::WallLattice(_))));
    }

    #[test]
    fn induction_refuses_mixed_evidence_by_name() {
        let portal = portal_maze(20, 20).expect("portal").rows;
        let pillar = pillar_maze(20, 20).expect("pillar").rows;
        let error = induce(&[portal, pillar]).expect_err("mixed portal");
        assert!(error.contains("disagree on the portal row"), "{error}");
        let horizontal = vec![
            "#######".to_string(),
            "#.....#".to_string(),
            "#.#.#.#".to_string(),
            "#.....#".to_string(),
            "#######".to_string(),
        ];
        let learned = induce(&[horizontal]).expect("induce horizontal");
        assert!(learned
            .atoms
            .iter()
            .any(|atom| matches!(atom, SpatialAtom::MirrorAxis(Axis::Horizontal))));
    }

    #[test]
    fn each_atom_validates_independently_of_its_generator() {
        let layout = portal_maze(20, 20).expect("portal");
        for atom in &layout.atoms {
            assert!(validate_atom(&layout, *atom).is_ok(), "{atom:?}");
        }
        // Break symmetry only.
        let mut broken = layout.clone();
        let y = 1;
        let x = 1;
        let mut row = broken.rows[y].chars().collect::<Vec<_>>();
        row[x] = '#';
        broken.rows[y] = row.into_iter().collect();
        assert!(validate_atom(&broken, SpatialAtom::MirrorAxis(Axis::Vertical)).is_err());
        // Break connectivity only: isolate the free cell at (1, 1).
        let mut walled = layout.clone();
        for (x, y) in [(2usize, 1usize), (1, 2)] {
            let mut row = walled.rows[y].chars().collect::<Vec<_>>();
            row[x] = '#';
            walled.rows[y] = row.into_iter().collect();
        }
        assert!(walled.is_free(1, 1));
        assert!(validate_atom(&walled, SpatialAtom::ConnectedFree).is_err());
        // Break the gate only.
        let mut gated = layout.clone();
        let gate = gated.house.as_ref().expect("house").gate[0];
        let mut row = gated.rows[gate.1 as usize].chars().collect::<Vec<_>>();
        row[gate.0 as usize] = '#';
        gated.rows[gate.1 as usize] = row.into_iter().collect();
        let atom = SpatialAtom::CentralEnclosure(Enclosure::default());
        assert!(validate_atom(&gated, atom).is_err());
    }
}
