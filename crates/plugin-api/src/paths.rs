//! One policy for XDG-derived cache and state roots shared by the host,
//! reader, and service.

use std::path::PathBuf;

/// `<XDG_CACHE_HOME|~/.cache|tmp>/<app>`.
pub fn cache_dir(app: &str) -> PathBuf {
    if let Some(cache) = std::env::var_os("XDG_CACHE_HOME") {
        return PathBuf::from(cache).join(app);
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".cache").join(app);
    }
    std::env::temp_dir().join(app)
}

/// `<XDG_STATE_HOME|~/.local/state|tmp>/<app>`.
pub fn state_dir(app: &str) -> PathBuf {
    if let Some(value) = std::env::var_os("XDG_STATE_HOME") {
        return PathBuf::from(value).join(app);
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".local/state").join(app);
    }
    std::env::temp_dir().join(app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roots_end_with_the_application_component() {
        assert!(cache_dir("rheo-test-cache").ends_with("rheo-test-cache"));
        assert!(state_dir("rheo-test-state").ends_with("rheo-test-state"));
    }
}
