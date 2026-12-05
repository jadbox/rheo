//! Unified condense/simplify routing and safe persistence across
//! `.rhl` logic, source code, and prose documents.

mod args;
pub mod intent;
pub mod join;
pub mod plugin;
pub mod route;
pub mod save;

pub use intent::{
    AskIntent, TargetKind, classify_intent, detect_target_kind, extract_chapter_cue,
    is_code_file_path, is_code_workspace_dir, is_protected_intent_word, strip_page_markers,
    target_in_question, wants_apply, wants_overwrite, wants_page_numbers,
};
pub use join::{JoinMap, JoinReport, join_files, join_quantities};
pub use plugin::SimplifyPlugin;
pub use route::{EditApplier, NoEditApplier, ProseRunner, SimplifyRequest, execute};
pub use save::{condensed_output_path, offer_or_save_condensed};
