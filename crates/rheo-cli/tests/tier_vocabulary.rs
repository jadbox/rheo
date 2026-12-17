//! Cross-crate falsifier: every surface tier table must agree with the
//! canonical `plugin-api` label/parsing table wherever their meanings overlap.

use plugin_api::Tier as CanonicalTier;
use rheo_effect::ResponseTier;
use rheo_read::query::multidoc::Tier as ReadTier;
use rheo_reason::complex::Tier as ReasonTier;
use rheo_reason::form_spec::FormTier;

fn assert_agrees<T: Copy + PartialEq + std::fmt::Debug>(
    tier: T,
    canonical: CanonicalTier,
    label: &str,
    title: &str,
    parse: fn(&str) -> Option<T>,
) {
    assert_eq!(canonical.label(), label);
    assert_eq!(canonical.title(), title);
    assert_eq!(parse(label), Some(tier));
    assert_eq!(parse(title), Some(tier));
    assert_eq!(CanonicalTier::from_label(label), Some(canonical));
    assert_eq!(CanonicalTier::from_label(title), Some(canonical));
}

#[test]
fn reason_and_effect_tiers_share_canonical_labels_and_parsing() {
    for (tier, canonical) in [
        (ReasonTier::Predicted, CanonicalTier::Predicted),
        (ReasonTier::Inferred, CanonicalTier::Inferred),
        (ReasonTier::Observed, CanonicalTier::Observed),
        (ReasonTier::Hypothesized, CanonicalTier::Hypothesized),
        (ReasonTier::Hypothetical, CanonicalTier::Hypothetical),
    ] {
        assert_eq!(tier.canonical(), canonical);
        assert_agrees(
            tier,
            canonical,
            canonical.label(),
            canonical.title(),
            ReasonTier::from_label,
        );
        assert_eq!(tier.label(), canonical.label());
    }

    for (tier, canonical) in [
        (ResponseTier::Observed, CanonicalTier::Observed),
        (ResponseTier::Inferred, CanonicalTier::Inferred),
        (ResponseTier::Declared, CanonicalTier::Declared),
        (ResponseTier::Unknown, CanonicalTier::Unknown),
    ] {
        assert_eq!(tier.canonical(), canonical);
        assert_agrees(
            tier,
            canonical,
            canonical.label(),
            canonical.title(),
            ResponseTier::from_label,
        );
        assert_eq!(tier.label(), canonical.label());
    }
}

#[test]
fn read_and_form_tiers_share_canonical_labels_with_stable_surface_spelling() {
    for (tier, canonical) in [
        (ReadTier::Observed, CanonicalTier::Observed),
        (ReadTier::Coverage, CanonicalTier::Coverage),
        (ReadTier::Hypothetical, CanonicalTier::Hypothetical),
    ] {
        assert_eq!(tier.canonical(), canonical);
        assert_agrees(
            tier,
            canonical,
            canonical.label(),
            canonical.title(),
            ReadTier::from_label,
        );
        assert_eq!(tier.label(), canonical.title());
    }

    for (tier, canonical) in [
        (FormTier::Builtin, CanonicalTier::Builtin),
        (FormTier::Observed, CanonicalTier::Observed),
        (FormTier::Inferred, CanonicalTier::Inferred),
        (FormTier::Hypothetical, CanonicalTier::Hypothetical),
    ] {
        assert_eq!(tier.canonical(), canonical);
        assert_agrees(
            tier,
            canonical,
            canonical.label(),
            canonical.title(),
            FormTier::from_label,
        );
        assert_eq!(tier.label(), canonical.label());
    }
}

#[test]
fn host_title_case_tiers_use_the_canonical_table() {
    assert_eq!(
        rheo_host::domain::DOMAIN_TIER_INFERRED,
        CanonicalTier::Inferred.title()
    );
    assert_eq!(
        rheo_host::domain::DOMAIN_TIER_DECLARED,
        CanonicalTier::Declared.title()
    );
    assert_eq!(
        rheo_host::model::SHAPE_TIER,
        CanonicalTier::Inferred.title()
    );
    assert_eq!(
        CanonicalTier::from_label(rheo_host::domain::DOMAIN_TIER_DECLARED),
        Some(CanonicalTier::Declared)
    );
}
