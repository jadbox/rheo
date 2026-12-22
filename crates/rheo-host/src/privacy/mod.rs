//! Epistemic privacy membrane for shared learning artifacts.
//!
//! Private prompts, paths, symbols, and one-party episodes never enter shared
//! models or the learning ledger. Only allowlisted surface cues, blind HMAC
//! source references, hashed query keys, blinded structural candidates, and
//! `k >= 2` corroborated shapes may cross into the shared plane.

mod crypto;
mod episode;
mod scope;
mod scrub;
mod staging;
mod utility;

pub use crypto::{blind_party, hmac_sha256_hex, local_salt};
pub use episode::{
    BlindedCandidate, EPISODE_FILE, EpisodeRecord, PrivateEpisode, PrivateStore, abstract_episode,
    classify_refusal, emit_episode, emit_episode_at, learn_transitions, model_dir_for,
    read_episodes, repair_transitions,
};
pub use scope::{
    Scope, abstract_gap_signature, hash_existing_query_key, is_hashed_query_key, is_public_source,
    is_public_surface, query_key_for, source_ref, source_ref_with_salt, verify_scope,
    verify_source_privacy, verify_surface_privacy,
};
pub use scrub::{ScrubReport, scrub_model_dir};
pub use staging::{
    CorroborationChannel, FormActivity, MAX_PROMOTION_DEPTH, MAX_PROMOTION_PARTIES,
    MAX_PROMOTION_SLOTS, StageOutcome, StagingPool, StagingRecord, enfold_form,
    enfold_form_with_origin, field_counts, load_staging, promote_candidate_to_model,
    promote_staging, quiet_form, safe_origin_label, save_staging, stage_candidate, staging_bytes,
};
pub use utility::{PromotionReport, ablate_form_causality, promote_bounded, record_form_ablation};

#[cfg(test)]
mod tests;
