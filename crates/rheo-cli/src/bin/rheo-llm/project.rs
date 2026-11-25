//! Project profiles: one table for reproduction, check, and diagnostics.

use std::fs;
use std::path::Path;

pub(crate) struct ProjectProfile {
    pub name: &'static str,
    pub manifest: &'static str,
    pub repro: &'static str,
    pub check: Option<&'static str>,
    pub diagnostics: Option<&'static str>,
    pub test_script: bool,
}

pub(crate) const PROFILES: &[ProjectProfile] = &[
    ProjectProfile {
        name: "cargo",
        manifest: "Cargo.toml",
        repro: "cargo test",
        check: Some("cargo check"),
        diagnostics: Some("cargo check --message-format=json"),
        test_script: false,
    },
    ProjectProfile {
        name: "go",
        manifest: "go.mod",
        repro: "go test ./...",
        check: None,
        diagnostics: None,
        test_script: false,
    },
    ProjectProfile {
        name: "python",
        manifest: "pyproject.toml",
        repro: "pytest",
        check: None,
        diagnostics: None,
        test_script: false,
    },
    ProjectProfile {
        name: "node",
        manifest: "package.json",
        repro: "npm test",
        check: None,
        diagnostics: None,
        test_script: true,
    },
    ProjectProfile {
        name: "make",
        manifest: "Makefile",
        repro: "make test",
        check: None,
        diagnostics: None,
        test_script: false,
    },
];

pub(crate) fn discover(root: &Path) -> Option<&'static ProjectProfile> {
    PROFILES.iter().find(|profile| {
        let path = root.join(profile.manifest);
        if !path.is_file() {
            return false;
        }
        if profile.test_script {
            return fs::read_to_string(&path)
                .map(|text| text.contains("\"test\""))
                .unwrap_or(false);
        }
        true
    })
}

#[cfg(test)]
mod tests {
    use super::discover;
    use std::fs;
    use std::path::PathBuf;

    fn root(label: &str) -> PathBuf {
        let root = PathBuf::from("/tmp/opencode")
            .join("rheo-profile-tests")
            .join(format!("{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("root");
        root
    }

    #[test]
    fn manifests_select_one_profile() {
        let cargo = root("cargo");
        fs::write(cargo.join("Cargo.toml"), "[package]\n").expect("manifest");
        assert_eq!(discover(&cargo).map(|profile| profile.name), Some("cargo"));
        let _ = fs::remove_dir_all(&cargo);

        let go = root("go");
        fs::write(go.join("go.mod"), "module x\n").expect("manifest");
        assert_eq!(discover(&go).map(|profile| profile.name), Some("go"));
        let _ = fs::remove_dir_all(&go);

        let python = root("python");
        fs::write(python.join("pyproject.toml"), "[project]\n").expect("manifest");
        assert_eq!(
            discover(&python).map(|profile| profile.name),
            Some("python")
        );
        let _ = fs::remove_dir_all(&python);

        let make = root("make");
        fs::write(make.join("Makefile"), "test:\n").expect("manifest");
        assert_eq!(discover(&make).map(|profile| profile.name), Some("make"));
        let _ = fs::remove_dir_all(&make);
    }

    #[test]
    fn node_needs_a_test_script() {
        let node = root("node");
        fs::write(node.join("package.json"), "{\"scripts\":{}}").expect("manifest");
        assert!(discover(&node).is_none());
        fs::write(node.join("package.json"), "{\"scripts\":{\"test\":\"x\"}}").expect("manifest");
        assert_eq!(discover(&node).map(|profile| profile.name), Some("node"));
        let _ = fs::remove_dir_all(&node);
    }
}
