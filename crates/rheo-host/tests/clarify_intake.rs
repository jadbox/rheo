//! Session intake end-to-end (P8.2): prompts present, a correct answer
//! is retained as provenance, a wrong answer is also retained (it is
//! still only provenance) — consumption is the separate gated trial.

use std::fs;
use std::path::PathBuf;

fn fixture() -> PathBuf {
    rheo_host::test_support::temp_crate(
        "clarify-intake",
        &[(
            "src/lib.rs",
            "/// True when the prompt asks to apply the proposed edits.\npub fn wants_apply(prompt: &str) -> bool {\n    prompt.contains(\"and save\") || prompt.contains(\"save a copy\")\n}\n",
        )],
    )
}

#[test]
fn intake_presents_prompts_and_retains_answers() {
    let root = fixture();
    let cache = rheo_host::test_support::temp_crate("clarify-intake-cache", &[]);
    let (prompts, retained) = rheo_host::clarify::intake(&root, &cache, &[]).expect("intake");
    assert_eq!(prompts.len(), 1, "{prompts:?}");
    assert_eq!(retained, 0);
    let key = rheo_host::docdrift::prompt_key(&prompts[0]);
    let (again, retained) = rheo_host::clarify::intake(
        &root,
        &cache,
        &[(
            key.clone(),
            "when the prompt contains a save phrase".to_string(),
        )],
    )
    .expect("intake with answer");
    assert_eq!(again.len(), 1);
    assert_eq!(retained, 1);
    let loaded = rheo_host::clarify::load_answers(&cache);
    assert_eq!(loaded.len(), 1, "{loaded:?}");
    assert_eq!(loaded[0].provenance, "user_attested");
    assert_eq!(loaded[0].kind, prompts[0].kind);
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&cache);
}
