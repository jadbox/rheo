use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let root = manifest.join("../..");
    let git_dir = root.join(".git");
    println!(
        "cargo:rerun-if-changed={}",
        root.join("README.md").display()
    );
    if let Ok(head) = fs::read_to_string(git_dir.join("HEAD")) {
        println!("cargo:rerun-if-changed={}", git_dir.join("HEAD").display());
        if let Some(reference) = head.trim().strip_prefix("ref: ") {
            println!(
                "cargo:rerun-if-changed={}",
                git_dir.join(reference).display()
            );
            println!(
                "cargo:rerun-if-changed={}",
                git_dir.join("packed-refs").display()
            );
        }
    } else if let Ok(output) = Command::new("git")
        .args([
            "-C",
            manifest.to_str().unwrap_or("."),
            "rev-parse",
            "--git-path",
            "HEAD",
        ])
        .output()
        && output.status.success()
        && let Ok(path) = String::from_utf8(output.stdout)
    {
        println!(
            "cargo:rerun-if-changed={}",
            root.join(path.trim()).display()
        );
    }
    let hash = Command::new("git")
        .args(["-C", manifest.to_str().unwrap_or("."), "rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|hash| hash.trim().to_string())
        .filter(|hash| !hash.is_empty())
        .or_else(|| {
            std::env::var("RHEO_GIT_HASH")
                .ok()
                .filter(|hash| !hash.trim().is_empty())
        })
        .unwrap_or_else(|| "unknown".to_string());
    println!("cargo:rustc-env=RHEO_GIT_HASH={hash}");
}
