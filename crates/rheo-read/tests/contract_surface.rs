//! The explicit contract surface: an authored sentence checked against the
//! body, without rewriting the function's docstring. One proof, one refusal,
//! one missing target — the denominator is the surface's rows.

use std::path::Path;

#[test]
fn an_authored_surface_proves_refuses_and_names_a_missing_target() {
    let dir = std::env::temp_dir().join(format!("rheo-surface-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("temp");
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"surface\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    // A job-label doc: the surface carries the checkable sentence instead.
    std::fs::write(
        dir.join("src/lib.rs"),
        r#"
/// Define a conjunction.
pub fn conjunction(cache: Option<i32>, tail: &str) -> Option<i32> {
    if cache.is_none() {
        return None;
    }
    if tail.is_empty() {
        return None;
    }
    Some(cache.unwrap_or(0))
}
"#,
    )
    .unwrap();
    let surface = dir.join("contracts.tsv");
    std::fs::write(
        &surface,
        "# target<TAB>sentence\n\
         src/lib.rs:conjunction\tReturns the value when `cache` is present; `tail` is not empty. Otherwise `None`.\n\
         src/lib.rs:conjunction\tReturns the value when `cache` is present; `tail` is empty. Otherwise `None`.\n\
         src/lib.rs:missing\tReturns the value when `cache` is present. Otherwise `None`.\n",
    )
    .unwrap();
    let rows = rheo_read::contracts::check_surface(&dir, &surface);
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert_eq!(
        rows[0].verdict,
        rheo_read::contracts::SurfaceVerdict::Proved,
        "{rows:?}"
    );
    assert!(
        matches!(
            rows[1].verdict,
            rheo_read::contracts::SurfaceVerdict::Refused(_)
        ),
        "the wrong conjunction must refuse: {rows:?}"
    );
    assert!(
        matches!(
            rows[2].verdict,
            rheo_read::contracts::SurfaceVerdict::Refused(_)
        ),
        "a missing function must refuse: {rows:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_surface_is_a_named_refusal() {
    let dir = Path::new("/nonexistent");
    let rows = rheo_read::contracts::check_surface(dir, Path::new("/nonexistent/contracts.tsv"));
    assert_eq!(rows.len(), 1);
    assert!(matches!(
        rows[0].verdict,
        rheo_read::contracts::SurfaceVerdict::Refused(_)
    ));
}
