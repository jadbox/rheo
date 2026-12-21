//! Presentation: an explicit visual vocabulary supplied by the request.
//!
//! The program forms decide *which roles exist* in the world (actor,
//! adversary, collectible, wall). They do not decide how a role looks.
//! Terminal presentations map roles/states to explicit glyphs. Vector
//! presentations read an explicit `assets:` manifest mapping asset ids to SVG
//! fragments or bitmap paths; the engine embeds only declared assets and
//! refuses missing ids. No game art geometry lives in engine templates.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentationStyle {
    Terminal,
    VectorSvg,
}

impl PresentationStyle {
    pub fn label(self) -> &'static str {
        match self {
            Self::Terminal => "terminal",
            Self::VectorSvg => "vector-svg",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Actor,
    Adversary,
    Collectible,
    Wall,
}

impl Role {
    pub fn label(self) -> &'static str {
        match self {
            Self::Actor => "actor",
            Self::Adversary => "adversary",
            Self::Collectible => "collectible",
            Self::Wall => "wall",
        }
    }

    fn parse(token: &str) -> Option<Self> {
        match token.to_ascii_lowercase().as_str() {
            "actor" | "player" => Some(Self::Actor),
            "adversary" | "enemy" => Some(Self::Adversary),
            "collectible" | "collectible_pellet" | "pellet" => Some(Self::Collectible),
            "wall" => Some(Self::Wall),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssetKind {
    Svg,
    Bitmap,
}

impl AssetKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Svg => "svg",
            Self::Bitmap => "bitmap",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub id: String,
    pub kind: AssetKind,
    /// SVG fragment (24x24 logical box) or bitmap data URI.
    pub data: String,
    /// Manifest path or `inline` for diagnostics.
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct AssetManifest {
    pub manifest_path: Option<PathBuf>,
    pub assets: BTreeMap<String, Asset>,
    pub glyphs: BTreeMap<String, char>,
    pub background: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntitySkin {
    pub glyph: char,
    /// ANSI foreground colour, rendered by the terminal template.
    pub rgb: (u8, u8, u8),
    pub fill: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Presentation {
    pub style: PresentationStyle,
    pub skins: BTreeMap<Role, EntitySkin>,
    /// State-selected terminal glyphs (`actor.right=>`), supplied explicitly.
    pub glyph_variants: BTreeMap<(Role, String), char>,
    /// Vector asset manifest; every rendered role/state id must be declared.
    pub assets: Option<AssetManifest>,
}

impl Presentation {
    pub fn terminal() -> Self {
        let mut skins = BTreeMap::new();
        for (role, glyph, rgb, fill) in [
            (Role::Actor, '@', (255, 220, 0), "#ffdc50"),
            (Role::Adversary, 'E', (255, 79, 79), "#ff4f4f"),
            (Role::Collectible, '.', (255, 232, 163), "#ffe8a3"),
            (Role::Wall, '#', (47, 85, 255), "#2f55ff"),
        ] {
            skins.insert(
                role,
                EntitySkin {
                    glyph,
                    rgb,
                    fill: fill.to_string(),
                },
            );
        }
        Self {
            style: PresentationStyle::Terminal,
            skins,
            glyph_variants: BTreeMap::new(),
            assets: None,
        }
    }

    fn vector(manifest: AssetManifest) -> Self {
        let mut presentation = Self::terminal();
        presentation.style = PresentationStyle::VectorSvg;
        presentation.assets = Some(manifest);
        presentation
    }

    pub fn skin(&self, role: Role) -> &EntitySkin {
        self.skins
            .get(&role)
            .expect("every role has a default skin")
    }

    /// The explicit glyph for a role state, or the role's base glyph.
    pub fn glyph_for(&self, role: Role, state: &str) -> char {
        self.glyph_variants
            .get(&(role, state.to_ascii_lowercase()))
            .copied()
            .unwrap_or(self.skin(role).glyph)
    }

    pub fn background(&self) -> &str {
        self.assets
            .as_ref()
            .and_then(|manifest| manifest.background.as_deref())
            .unwrap_or("#070712")
    }

    pub fn asset(&self, id: &str) -> Option<&Asset> {
        self.assets
            .as_ref()
            .and_then(|manifest| manifest.assets.get(id))
    }

    /// Refuse a state glyph no composed kinetic form can render, and require
    /// every vector role/state asset id to be declared.
    pub fn check_states(&self, surface: &str) -> Result<(), String> {
        match crate::kinetic::plan_for_surface(surface) {
            Some(plan) => self.check_states_against(&plan),
            None if self.glyph_variants.is_empty() && self.assets.is_none() => Ok(()),
            None if self.style == PresentationStyle::VectorSvg => {
                Err(format!("vector-svg has no kinetic forms in `{surface}`"))
            }
            None => Err(format!(
                "presentation states have no kinetic form in `{surface}`"
            )),
        }
    }

    /// Check state glyphs and vector assets against a resolved/induced kinetic plan.
    pub fn check_states_against(&self, plan: &crate::kinetic::KineticPlan) -> Result<(), String> {
        for (role, state) in self.glyph_variants.keys() {
            if !plan.supports_state(role.label(), state) {
                return Err(format!(
                    "presentation state `{}.{state}` has no kinetic form",
                    role.label()
                ));
            }
        }
        if self.style == PresentationStyle::VectorSvg {
            let Some(manifest) = &self.assets else {
                return Err("`vector-svg` needs an explicit `assets:` manifest".to_string());
            };
            for role in [Role::Actor, Role::Adversary, Role::Collectible, Role::Wall] {
                if !manifest.assets.contains_key(role.label()) {
                    return Err(format!(
                        "presentation asset `{}` is not declared in manifest",
                        role.label()
                    ));
                }
            }
            for (role, state) in &plan.states {
                let key = format!("{role}.{state}");
                if !manifest.assets.contains_key(&key) {
                    return Err(format!(
                        "presentation asset `{key}` is not declared in manifest"
                    ));
                }
            }
        }
        Ok(())
    }

    /// Parse a request and an optional explicit `graphics:` field.
    ///
    /// Terminal: `graphics: terminal actor=C actor.right=>`.
    /// Vector: `graphics: vector-svg assets: path/to/manifest.json` (or
    /// `assets=path` inside `graphics:`). Inline shape names are gone; the
    /// manifest is the sole source of art.
    pub fn parse(request: &str, explicit: Option<&str>) -> Result<Self, String> {
        let mut specs = crate::directives::clauses(request, "graphics:");
        if let Some(explicit) = explicit
            && !explicit.trim().is_empty()
        {
            specs.push(explicit.trim().to_string());
        }
        let mut manifest_path: Option<String> = None;
        for clause in crate::directives::clauses(request, "assets:") {
            if let Some(previous) = &manifest_path
                && previous != &clause
            {
                return Err(format!(
                    "conflicting assets manifests: `{previous}` and `{clause}`"
                ));
            }
            manifest_path = Some(clause);
        }

        let mut style: Option<PresentationStyle> = None;
        let mut glyphs = BTreeMap::new();
        let mut variants = BTreeMap::new();
        for spec in &specs {
            for token in spec.split(|ch: char| ch.is_whitespace() || ch == ';' || ch == ',') {
                let token = token.trim();
                if token.is_empty() {
                    continue;
                }
                if let Some((role, value)) = token.split_once('=') {
                    let role = role.trim();
                    let value = value.trim();
                    if role.eq_ignore_ascii_case("assets") {
                        if let Some(previous) = &manifest_path
                            && previous != value
                        {
                            return Err(format!(
                                "conflicting assets manifests: `{previous}` and `{value}`"
                            ));
                        }
                        manifest_path = Some(value.to_string());
                        continue;
                    }
                    let (role, state) = match role.split_once('.') {
                        Some((role, state)) => (role, Some(state.trim().to_ascii_lowercase())),
                        None => (role, None),
                    };
                    let role = Role::parse(role)
                        .ok_or_else(|| format!("unsupported presentation role: `{role}`"))?;
                    let glyph = parse_glyph(value).ok_or_else(|| {
                        format!(
                            "inline presentation shape `{value}` removed; declare assets in an `assets:` manifest"
                        )
                    })?;
                    if let Some(state) = state {
                        variants.insert((role, state), glyph);
                    } else {
                        glyphs.insert(role, glyph);
                    }
                    continue;
                }
                match token.to_ascii_lowercase().as_str() {
                    "vector-svg" | "vector" | "svg" => {
                        set_style(&mut style, PresentationStyle::VectorSvg)?
                    }
                    "terminal" | "ascii" | "text" => {
                        set_style(&mut style, PresentationStyle::Terminal)?
                    }
                    other => {
                        return Err(format!("unsupported presentation token: `{other}`"));
                    }
                }
            }
        }
        if style.is_none() {
            let text_without_specs = planning_text(request);
            let vector_cue = [
                "vector-svg",
                "vector svg",
                "vector sprites",
                "vector sprite",
                "vector graphics",
                "vector graphic",
                "svg sprites",
                "svg sprite",
            ]
            .iter()
            .any(|cue| text_without_specs.contains(cue));
            if vector_cue {
                style = Some(PresentationStyle::VectorSvg);
            }
        }
        let style = style.unwrap_or(PresentationStyle::Terminal);
        let manifest = match &manifest_path {
            Some(path) => Some(load_manifest(path)?),
            None => None,
        };
        if (!glyphs.is_empty() || !variants.is_empty()) && style != PresentationStyle::Terminal {
            return Err("a presentation glyph needs `terminal`".to_string());
        }
        let mut presentation = match style {
            PresentationStyle::Terminal => {
                let mut presentation = Presentation::terminal();
                presentation.assets = manifest;
                presentation
            }
            PresentationStyle::VectorSvg => {
                let Some(manifest) = manifest else {
                    return Err("`vector-svg` needs an explicit `assets:` manifest".to_string());
                };
                if manifest.assets.is_empty() {
                    return Err("`vector-svg` manifest has no declared assets".to_string());
                }
                Presentation::vector(manifest)
            }
        };
        if let Some(manifest) = &presentation.assets {
            for (key, glyph) in &manifest.glyphs {
                let (role, state) = match key.split_once('.') {
                    Some((role, state)) => (role, Some(state.to_ascii_lowercase())),
                    None => (key.as_str(), None),
                };
                let role = Role::parse(role)
                    .ok_or_else(|| format!("manifest glyph has unsupported role `{key}`"))?;
                if let Some(state) = state {
                    variants.insert((role, state), *glyph);
                } else {
                    glyphs.insert(role, *glyph);
                }
            }
        }
        for (role, glyph) in glyphs {
            if let Some(skin) = presentation.skins.get_mut(&role) {
                skin.glyph = glyph;
            }
        }
        presentation.glyph_variants = variants;
        Ok(presentation)
    }
}

fn load_manifest(path: &str) -> Result<AssetManifest, String> {
    let manifest_path = Path::new(path);
    let text = std::fs::read_to_string(manifest_path)
        .map_err(|error| format!("assets manifest `{path}`: {error}"))?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| format!("assets manifest `{path}`: {error}"))?;
    let base = manifest_path.parent().unwrap_or_else(|| Path::new("."));
    let mut manifest = AssetManifest {
        manifest_path: Some(manifest_path.to_path_buf()),
        ..Default::default()
    };
    if let Some(background) = value.get("background").and_then(serde_json::Value::as_str) {
        manifest.background = Some(background.to_string());
    }
    if let Some(glyphs) = value.get("glyphs").and_then(serde_json::Value::as_object) {
        for (key, item) in glyphs {
            let glyph = item
                .as_str()
                .and_then(parse_glyph)
                .ok_or_else(|| format!("assets manifest `{path}`: glyph `{key}` is invalid"))?;
            manifest.glyphs.insert(key.clone(), glyph);
        }
    }
    let Some(assets) = value.get("assets").and_then(serde_json::Value::as_object) else {
        if manifest.glyphs.is_empty() {
            return Err(format!("assets manifest `{path}`: missing `assets` object"));
        }
        return Ok(manifest);
    };
    for (id, item) in assets {
        let asset = if let Some(inline) = item.get("svg").and_then(serde_json::Value::as_str) {
            Asset {
                id: id.clone(),
                kind: AssetKind::Svg,
                data: inline.to_string(),
                source: "inline".to_string(),
            }
        } else {
            let entry_path = item
                .as_str()
                .or_else(|| item.get("path").and_then(serde_json::Value::as_str))
                .ok_or_else(|| {
                    format!("assets manifest `{path}`: asset `{id}` needs a path or inline svg")
                })?;
            let resolved = resolve_asset_path(base, entry_path);
            let ext = resolved
                .extension()
                .and_then(|ext| ext.to_str())
                .map(str::to_ascii_lowercase)
                .unwrap_or_default();
            match ext.as_str() {
                "svg" => {
                    let data = std::fs::read_to_string(&resolved).map_err(|error| {
                        format!(
                            "presentation asset `{id}` missing `{}`: {error}",
                            resolved.display()
                        )
                    })?;
                    Asset {
                        id: id.clone(),
                        kind: AssetKind::Svg,
                        data,
                        source: resolved.display().to_string(),
                    }
                }
                "png" | "jpg" | "jpeg" | "gif" | "webp" => {
                    let bytes = std::fs::read(&resolved).map_err(|error| {
                        format!(
                            "presentation asset `{id}` missing `{}`: {error}",
                            resolved.display()
                        )
                    })?;
                    let mime = if ext == "jpg" { "jpeg" } else { &ext };
                    Asset {
                        id: id.clone(),
                        kind: AssetKind::Bitmap,
                        data: format!("data:image/{mime};base64,{}", base64(&bytes)),
                        source: resolved.display().to_string(),
                    }
                }
                _ => {
                    return Err(format!(
                        "presentation asset `{id}` has unsupported kind `{ext}`"
                    ));
                }
            }
        };
        manifest.assets.insert(id.clone(), asset);
    }
    Ok(manifest)
}

fn resolve_asset_path(base: &Path, path: &str) -> PathBuf {
    let candidate = Path::new(path);
    if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        base.join(candidate)
    }
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = *chunk.get(1).unwrap_or(&0);
        let b2 = *chunk.get(2).unwrap_or(&0);
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0b11) << 4) | (b1 >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(((b1 & 0b1111) << 2) | (b2 >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(b2 & 0b11_1111) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Render the manifest assets and generic asset-lookup/draw helpers as Rust.
/// The template calls `draw_asset(role, state, ...)`; no game geometry is in
/// the engine template.
pub fn asset_source(presentation: &Presentation) -> Option<String> {
    if presentation.style != PresentationStyle::VectorSvg {
        return None;
    }
    let manifest = presentation.assets.as_ref()?;
    let mut consts = String::new();
    let mut arms = String::new();
    for (index, (id, asset)) in manifest.assets.iter().enumerate() {
        let name = format!("ASSET_{index}");
        let mut hashes = 2usize;
        loop {
            let closing = format!("\"{}", "#".repeat(hashes));
            if !asset.data.contains(&closing) {
                break;
            }
            hashes += 1;
            if hashes > 12 {
                break;
            }
        }
        let hashes_text = "#".repeat(hashes);
        consts.push_str(&format!(
            "const {name}: &str = r{hashes_text}\"{}\"{hashes_text};\n",
            asset.data
        ));
        arms.push_str(&format!(
            "        {id:?} => ({:?}, {name}),\n",
            asset.kind.label()
        ));
    }
    Some(format!(
        "// Presentation assets manifest: {} ({} asset(s))\n{consts}\nfn presentation_asset(role: &str, state: &str) -> (&'static str, &'static str) {{\n    let key = if state.is_empty() {{\n        role.to_string()\n    }} else {{\n        format!(\"{{role}}.{{state}}\")\n    }};\n    match key.as_str() {{\n{arms}        other => panic!(\"undeclared presentation asset `{{other}}`\"),\n    }}\n}}\n\nfn draw_asset(\n    svg: &mut String,\n    role: &str,\n    state: &str,\n    x: f64,\n    y: f64,\n    cell: f64,\n    fill: &str,\n) {{\n    let (kind, data) = presentation_asset(role, state);\n    match kind {{\n        \"svg\" => svg.push_str(&format!(\n            \"<g transform=\\\"translate({{:.2}} {{:.2}}) scale({{:.4}})\\\" fill=\\\"{{fill}}\\\">{{data}}</g>\",\n            x - cell / 2.0,\n            y - cell / 2.0,\n            cell / 24.0\n        )),\n        \"bitmap\" => svg.push_str(&format!(\n            \"<image href=\\\"{{data}}\\\" x=\\\"{{:.2}}\\\" y=\\\"{{:.2}}\\\" width=\\\"{{cell:.2}}\\\" height=\\\"{{cell:.2}}\\\"/>\",\n            x - cell / 2.0,\n            y - cell / 2.0\n        )),\n        _ => panic!(\"unknown presentation asset kind `{{kind}}`\"),\n    }}\n}}\n",
        manifest
            .manifest_path
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "inline".to_string()),
        manifest.assets.len()
    ))
}

fn set_style(style: &mut Option<PresentationStyle>, next: PresentationStyle) -> Result<(), String> {
    match style {
        Some(current) if *current != next => Err(format!(
            "conflicting presentation styles: {} and {}",
            current.label(),
            next.label()
        )),
        _ => {
            *style = Some(next);
            Ok(())
        }
    }
}

fn parse_glyph(value: &str) -> Option<char> {
    let mut chars = value.chars();
    let glyph = chars.next()?;
    if chars.next().is_some() || !glyph.is_ascii_graphic() {
        return None;
    }
    if matches!(glyph, '\'' | '"' | '\\' | '{' | '}' | ';') {
        return None;
    }
    Some(glyph)
}

/// The request's planning text: lowercased, with explicit directives
/// removed so presentation words never select program forms.
pub fn planning_text(request: &str) -> String {
    crate::directives::planning_text(request)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest_path() -> String {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/vector/manifest.json"
        )
        .to_string()
    }

    fn vector_request() -> String {
        format!(
            "a 20x20 maze with ghosts, pellets, score graphics: vector-svg assets: {}",
            manifest_path()
        )
    }

    #[test]
    fn default_is_a_neutral_terminal_skin() {
        let presentation =
            Presentation::parse("a 20x20 maze with ghosts, pellets", None).expect("presentation");
        assert_eq!(presentation.style, PresentationStyle::Terminal);
        assert_eq!(presentation.skin(Role::Actor).glyph, '@');
        assert_eq!(presentation.skin(Role::Adversary).glyph, 'E');
        assert!(presentation.assets.is_none());
    }

    #[test]
    fn vector_style_requires_an_assets_manifest_and_embeds_declared_assets() {
        let error = Presentation::parse("a 20x20 maze with ghost sprites, vector sprites", None)
            .expect_err("manifest required");
        assert!(
            error.contains("needs an explicit `assets:` manifest"),
            "{error}"
        );
        let presentation = Presentation::parse(&vector_request(), None).expect("presentation");
        assert_eq!(presentation.style, PresentationStyle::VectorSvg);
        let manifest = presentation.assets.as_ref().expect("manifest");
        assert!(manifest.assets.contains_key("adversary.pursue"));
        assert!(manifest.assets.contains_key("actor.right"));
        assert_eq!(
            presentation.asset("wall").expect("wall").kind,
            AssetKind::Svg
        );
        assert!(presentation.check_states("maze_surface").is_ok());
        let source = asset_source(&presentation).expect("asset source");
        assert!(source.contains("fn presentation_asset"));
        assert!(source.contains("adversary.evade"));
        assert!(!source.contains("fn draw_shape"));
    }

    #[test]
    fn manifest_path_assets_load_and_missing_or_undeclared_assets_refuse() {
        let root = std::env::temp_dir().join(format!(
            "rheo-assets-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|time| time.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(root.join("art")).unwrap();
        std::fs::write(
            root.join("art/a.svg"),
            "<circle cx=\"12\" cy=\"12\" r=\"8\"/>",
        )
        .unwrap();
        std::fs::write(root.join("art/a.png"), [0x89u8, b'P', b'N', b'G']).unwrap();
        let manifest = serde_json::json!({
            "assets": {
                "actor": "art/a.svg",
                "adversary": {"path": "art/a.png"},
                "collectible": {"svg": "<circle cx=\"12\" cy=\"12\" r=\"2\"/> "},
                "wall": {"svg": "<rect width=\"24\" height=\"24\"/> "}
            }
        });
        let path = root.join("manifest.json");
        std::fs::write(&path, serde_json::to_string(&manifest).unwrap()).unwrap();
        let request = format!(
            "a 20x20 maze with ghosts graphics: vector-svg assets: {}",
            path.display()
        );
        let presentation = Presentation::parse(&request, None).expect("manifest");
        assert_eq!(presentation.asset("actor").unwrap().kind, AssetKind::Svg);
        let bitmap = presentation.asset("adversary").unwrap();
        assert_eq!(bitmap.kind, AssetKind::Bitmap);
        assert!(bitmap.data.starts_with("data:image/png;base64,"));
        // Missing state assets refuse by id rather than fall back to the base.
        let error = presentation
            .check_states("maze_surface")
            .expect_err("missing states");
        assert!(error.contains("presentation asset `actor.up`"), "{error}");

        let missing = serde_json::json!({"assets": {"actor": "art/missing.svg"}});
        let missing_path = root.join("missing.json");
        std::fs::write(&missing_path, serde_json::to_string(&missing).unwrap()).unwrap();
        let request = format!(
            "a 20x20 maze graphics: vector-svg assets: {}",
            missing_path.display()
        );
        let error = Presentation::parse(&request, None).expect_err("missing file");
        assert!(
            error.contains("presentation asset `actor` missing"),
            "{error}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn engine_vector_template_contains_no_game_geometry() {
        let template = include_str!("../templates/role_render_vector.rs");
        for forbidden in [
            "draw_shape",
            "polygon points",
            "path d=",
            "circle cx",
            "MODE_EVADE",
            "ghost",
            "wedge",
        ] {
            assert!(
                !template.contains(forbidden),
                "template still contains `{forbidden}`"
            );
        }
        assert!(template.contains("draw_asset"));
        let presentation = Presentation::parse(&vector_request(), None).expect("presentation");
        let source = asset_source(&presentation).expect("source");
        assert!(source.contains("adversary.evade"));
        let manifest = presentation.assets.as_ref().unwrap();
        assert_eq!(manifest.assets.len(), 12);
    }

    #[test]
    fn terminal_glyph_manifest_is_read_when_no_assets_are_needed() {
        let root = std::env::temp_dir().join(format!(
            "rheo-glyph-manifest-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|time| time.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("glyphs.json");
        std::fs::write(
            &path,
            serde_json::json!({"glyphs": {"actor": "A", "actor.up": "^"}}).to_string(),
        )
        .unwrap();
        let presentation = Presentation::parse(
            &format!("a 20x20 maze graphics: terminal assets: {}", path.display()),
            None,
        )
        .expect("glyph manifest");
        assert_eq!(presentation.skin(Role::Actor).glyph, 'A');
        assert_eq!(presentation.glyph_for(Role::Actor, "up"), '^');
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn inline_shapes_are_refused_by_name() {
        let error =
            Presentation::parse("a 20x20 maze graphics: vector-svg", None).expect_err("manifest");
        assert!(
            error.contains("`vector-svg` needs an explicit `assets:` manifest"),
            "{error}"
        );
        let error = Presentation::parse("a 20x20 maze graphics: terminal actor=blob", None)
            .expect_err("shape");
        assert!(
            error.contains("inline presentation shape `blob` removed"),
            "{error}"
        );
        let error = Presentation::parse("a 20x20 maze graphics: sparkle", None).expect_err("token");
        assert!(
            error.contains("unsupported presentation token: `sparkle`"),
            "{error}"
        );
        let error = Presentation::parse("a 20x20 maze graphics: terminal adversary=ghost", None)
            .expect_err("multi-char");
        assert!(
            error.contains("inline presentation shape `ghost` removed"),
            "{error}"
        );
    }

    #[test]
    fn planning_text_drops_graphics_and_assets_so_art_does_not_select_forms() {
        let text = planning_text(&format!(
            "a 20x30 snake with food, score graphics: vector-svg assets: {}",
            manifest_path()
        ));
        assert!(!text.contains("vector-svg"), "{text}");
        assert!(!text.contains("manifest.json"), "{text}");
        assert!(text.contains("snake"), "{text}");
    }

    #[test]
    fn terminal_glyphs_are_supplied_explicitly_and_manifest_glyphs_work() {
        let presentation = Presentation::parse(
            "a 20x20 maze with ghosts, pellets graphics: terminal actor=C adversary=M collectible=o wall=#",
            None,
        )
        .expect("presentation");
        assert_eq!(presentation.style, PresentationStyle::Terminal);
        assert_eq!(presentation.skin(Role::Actor).glyph, 'C');
        assert_eq!(presentation.skin(Role::Adversary).glyph, 'M');
        assert_eq!(presentation.skin(Role::Collectible).glyph, 'o');
        assert_eq!(presentation.skin(Role::Wall).glyph, '#');
        let error = Presentation::parse(
            &format!(
                "a 20x20 maze with ghosts graphics: vector-svg actor=C assets: {}",
                manifest_path()
            ),
            None,
        )
        .expect_err("glyph on vector");
        assert!(error.contains("glyph needs `terminal`"), "{error}");
    }

    #[test]
    fn state_selected_glyphs_are_parsed_and_default_to_the_base_skin() {
        let presentation = Presentation::parse(
            "a 20x20 maze with ghosts graphics: terminal actor=C actor.right=> actor.left=< adversary=M",
            None,
        )
        .expect("presentation");
        assert_eq!(presentation.glyph_for(Role::Actor, "left"), '<');
        assert_eq!(presentation.glyph_for(Role::Actor, "right"), '>');
        assert_eq!(presentation.glyph_for(Role::Actor, "up"), 'C');
        assert_eq!(presentation.glyph_for(Role::Adversary, "chase"), 'M');
    }

    #[test]
    fn a_state_glyph_without_a_kinetic_form_refuses_by_name() {
        let ok = Presentation::parse(
            "a 20x20 maze with ghosts graphics: terminal actor.right=> adversary.evade=W collectible.special=o",
            None,
        )
        .expect("presentation");
        assert!(ok.check_states("maze_surface").is_ok());
        let unsupported = Presentation::parse(
            "a 20x20 maze with ghosts graphics: terminal adversary.frightened=W",
            None,
        )
        .expect("presentation");
        let error = unsupported
            .check_states("maze_surface")
            .expect_err("no kinetic form");
        assert!(error.contains("adversary.frightened"), "{error}");
        assert!(error.contains("no kinetic form"), "{error}");
    }
}
