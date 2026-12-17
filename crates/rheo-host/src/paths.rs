//! One resolution point for shared runtime paths: lexicons, XDG state/cache
//! roots, and model directories. Surfaces consume these helpers instead of
//! keeping parallel `RHEO_*` / ancestor-walk implementations.

use std::path::PathBuf;

/// WordNet/VerbNet resolution: `RHEO_LEXICONS`, cwd, or an ancestor's
/// `training/lexicons`. Shared by the CLI and OpenAI service.
pub fn find_lexicons() -> Option<(PathBuf, Option<PathBuf>)> {
    let mut starts: Vec<PathBuf> = Vec::new();
    if let Some(dir) = std::env::var_os("RHEO_LEXICONS") {
        starts.push(PathBuf::from(dir));
    }
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        starts.push(parent.to_path_buf());
    }
    for start in starts {
        for dir in start.ancestors() {
            let roots = [dir.to_path_buf(), dir.join("training/lexicons")];
            if let Some(root) = roots
                .into_iter()
                .find(|root| root.join("wordnet-3.1/dict").is_dir())
            {
                let wordnet = root.join("wordnet-3.1/dict");
                let verbnet = root.join("verbnet-3.3");
                return Some((wordnet, verbnet.is_dir().then_some(verbnet)));
            }
        }
    }
    None
}

/// Default service state directory: XDG state home or `~/.local/state`.
pub fn default_state_dir() -> PathBuf {
    plugin_api::paths::state_dir("rheo")
}

/// Locate a declared domain pack (`corpora/packs/<name>`) from `$RHEO_PACKS`,
/// the cwd, or an ancestor of the executable. One discovery rule for CLI and
/// service.
pub fn find_pack_file(name: &str) -> Option<PathBuf> {
    let mut starts: Vec<PathBuf> = Vec::new();
    if let Some(dir) = std::env::var_os("RHEO_PACKS") {
        let root = PathBuf::from(dir);
        let path = root.join(name);
        if path.is_file() {
            return Some(path);
        }
        starts.push(root);
    }
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        starts.push(parent.to_path_buf());
    }
    for start in starts {
        for dir in start.ancestors() {
            let path = dir.join("corpora/packs").join(name);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}
