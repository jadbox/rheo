//! P11.6 witness leg: declared complementary antonyms.

use std::path::Path;

#[test]
fn complementary_holds_only_for_the_declared_antonym() {
    let dir = std::env::temp_dir().join(format!("rheo-states-witness-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("states.tsv");
    std::fs::write(
        &path,
        "open\topen\tclosed\tcomplementary\t\nclosed\tclosed\topen\tcomplementary\t\nblue\tblue\t\t\tcolor\n",
    )
    .expect("states file");
    let states = rheo_read::states::States::load(Path::new(&path)).expect("states");
    // `self.complementary.get(&left).is_some_and(|antonym| *antonym == right)`
    assert!(states.complementary("open", "closed"));
    assert!(states.complementary("closed", "open"));
    assert!(!states.complementary("open", "open"));
    assert!(!states.complementary("open", "blue"));
    let _ = std::fs::remove_dir_all(&dir);
}
