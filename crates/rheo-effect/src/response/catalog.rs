//! Phase 11.2 (decision 0201): the deterministic `ResponseKind` catalog and
//! total selector over `(intent, status, tier, has_next, frame)`.
//!
//! Guards are closed predicate data, never closures, and `ResponseCatalog::new`
//! enforces pairwise disjointness at load time (Neon 11.0a): no row can shadow
//! another, so selection is order-independent and lifting to `.rhl` later is
//! lossless.

use crate::{Act, Intent, ResponseTier, Status};

/// The pragmatic frame of a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    Literal,
    Service,
    Document,
    Repair,
}

/// The closed selection context over an `Envelope` plus request intent/frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResponseContext {
    pub intent: Intent,
    pub status: Status,
    pub tier: ResponseTier,
    pub has_next: bool,
    pub frame: Frame,
}

/// Closed intent matcher so profile/courtesy rows stay strictly disjoint from
/// general answer rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntentMatch {
    Any,
    Is(Intent),
    Not(&'static [Intent]),
}

impl IntentMatch {
    fn matches(self, intent: Intent) -> bool {
        match self {
            Self::Any => true,
            Self::Is(expected) => intent == expected,
            Self::Not(excluded) => !excluded.contains(&intent),
        }
    }

    fn overlaps(self, other: Self) -> bool {
        match (self, other) {
            (Self::Any, _) | (_, Self::Any) => true,
            (Self::Is(a), Self::Is(b)) => a == b,
            (Self::Is(a), Self::Not(excluded)) | (Self::Not(excluded), Self::Is(a)) => {
                !excluded.contains(&a)
            }
            // Two `Not` sets overlap whenever any variant of `Intent` is
            // outside both exclusion lists.
            (Self::Not(a), Self::Not(b)) => ALL_INTENTS
                .iter()
                .any(|intent| !a.contains(intent) && !b.contains(intent)),
        }
    }
}

const ALL_INTENTS: &[Intent] = &[
    Intent::Question,
    Intent::Compact,
    Intent::AuditLogic,
    Intent::Transform,
    Intent::Repair,
    Intent::Construct,
    Intent::Action,
    Intent::Unsupported,
    Intent::Profile,
    Intent::Courtesy,
    Intent::Refuse,
    Intent::Other,
];

/// Closed predicate data over `ResponseContext`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guard {
    pub intent: IntentMatch,
    pub status: Option<Status>,
    pub tier: Option<ResponseTier>,
    pub has_next: Option<bool>,
    pub frame: Option<Frame>,
}

impl Guard {
    pub const fn any() -> Self {
        Self {
            intent: IntentMatch::Any,
            status: None,
            tier: None,
            has_next: None,
            frame: None,
        }
    }

    pub fn matches(&self, ctx: &ResponseContext) -> bool {
        self.intent.matches(ctx.intent)
            && self.status.is_none_or(|s| s == ctx.status)
            && self.tier.is_none_or(|t| t == ctx.tier)
            && self.has_next.is_none_or(|n| n == ctx.has_next)
            && self.frame.is_none_or(|f| f == ctx.frame)
    }

    /// True when there exists at least one `ResponseContext` matching both
    /// guards. Used at catalog load time to reject shadowed/overlapping rows.
    /// Returns `true` when `self.intent.overlaps(other.intent) && opt_overlaps(self.status, other.status) && opt_overlaps(self.tier, other.tier) && opt_overlaps(self.has_next, other.has_next) && opt_overlaps(self.frame, other.frame)`.
    pub fn overlaps(&self, other: &Self) -> bool {
        self.intent.overlaps(other.intent)
            && opt_overlaps(self.status, other.status)
            && opt_overlaps(self.tier, other.tier)
            && opt_overlaps(self.has_next, other.has_next)
            && opt_overlaps(self.frame, other.frame)
    }
}

fn opt_overlaps<T: PartialEq>(a: Option<T>, b: Option<T>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => x == y,
        _ => true,
    }
}

/// One row in the response catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResponseKind {
    pub name: &'static str,
    pub acts: &'static [Act],
    pub guard: Guard,
    pub template: &'static str,
}

/// A validated, pairwise-disjoint catalog of `ResponseKind` rows.
#[derive(Debug, Clone)]
pub struct ResponseCatalog {
    rows: Vec<ResponseKind>,
}

impl ResponseCatalog {
    /// Validate uniqueness and pairwise guard disjointness. An overlapping
    /// pair refuses by name so no row can silently shadow another.
    pub fn new(rows: Vec<ResponseKind>) -> Result<Self, String> {
        for (i, a) in rows.iter().enumerate() {
            for b in &rows[i + 1..] {
                if a.name == b.name {
                    return Err(format!("duplicate_response_kind: `{}`", a.name));
                }
                if a.guard.overlaps(&b.guard) {
                    return Err(format!(
                        "overlapping_guards: `{}` and `{}` overlap",
                        a.name, b.name
                    ));
                }
            }
        }
        Ok(Self { rows })
    }

    /// Total deterministic selection over the closed context.
    pub fn select(&self, ctx: &ResponseContext) -> Result<&ResponseKind, &'static str> {
        self.rows
            .iter()
            .find(|row| row.guard.matches(ctx))
            .ok_or("no_response_kind")
    }

    pub fn rows(&self) -> &[ResponseKind] {
        &self.rows
    }
}

const NON_PERSONA: &[Intent] = &[Intent::Profile, Intent::Courtesy];

/// The default Data-register catalog: disjoint guards, zero filler, no
/// `Evaluate` in the default table, and `Solicit` only when `has_next == true`.
pub fn default_catalog() -> ResponseCatalog {
    ResponseCatalog::new(vec![
        ResponseKind {
            name: "profile",
            acts: &[Act::Inform],
            guard: Guard {
                intent: IntentMatch::Is(Intent::Profile),
                status: Some(Status::Ok),
                ..Guard::any()
            },
            template: "{answer}",
        },
        ResponseKind {
            name: "courtesy",
            acts: &[Act::Acknowledge],
            guard: Guard {
                intent: IntentMatch::Is(Intent::Courtesy),
                status: Some(Status::Ok),
                ..Guard::any()
            },
            template: "{answer}",
        },
        ResponseKind {
            name: "inference_with_next",
            acts: &[Act::Derive, Act::Solicit],
            guard: Guard {
                intent: IntentMatch::Not(NON_PERSONA),
                status: Some(Status::Ok),
                tier: Some(ResponseTier::Inferred),
                has_next: Some(true),
                frame: None,
            },
            template: "Inferred: {answer} {next}",
        },
        ResponseKind {
            name: "inference",
            acts: &[Act::Derive],
            guard: Guard {
                intent: IntentMatch::Not(NON_PERSONA),
                status: Some(Status::Ok),
                tier: Some(ResponseTier::Inferred),
                has_next: Some(false),
                frame: None,
            },
            template: "Inferred: {answer}",
        },
        ResponseKind {
            name: "answer_with_next",
            acts: &[Act::Inform, Act::Solicit],
            guard: Guard {
                intent: IntentMatch::Not(NON_PERSONA),
                status: Some(Status::Ok),
                tier: Some(ResponseTier::Observed),
                has_next: Some(true),
                frame: None,
            },
            template: "{answer} {next}",
        },
        ResponseKind {
            name: "answer",
            acts: &[Act::Inform],
            guard: Guard {
                intent: IntentMatch::Not(NON_PERSONA),
                status: Some(Status::Ok),
                tier: Some(ResponseTier::Observed),
                has_next: Some(false),
                frame: None,
            },
            template: "{answer}",
        },
        ResponseKind {
            name: "declared_with_next",
            acts: &[Act::Inform, Act::Solicit],
            guard: Guard {
                intent: IntentMatch::Not(NON_PERSONA),
                status: Some(Status::Ok),
                tier: Some(ResponseTier::Declared),
                has_next: Some(true),
                frame: None,
            },
            template: "Declared: {answer} {next}",
        },
        ResponseKind {
            name: "declared",
            acts: &[Act::Inform],
            guard: Guard {
                intent: IntentMatch::Not(NON_PERSONA),
                status: Some(Status::Ok),
                tier: Some(ResponseTier::Declared),
                has_next: Some(false),
                frame: None,
            },
            template: "Declared: {answer}",
        },
        ResponseKind {
            name: "refuse",
            acts: &[Act::Refuse],
            guard: Guard {
                status: Some(Status::Refused),
                ..Guard::any()
            },
            template: "Refused: {reason} {next}",
        },
        ResponseKind {
            name: "clarify",
            acts: &[Act::Clarify, Act::Solicit],
            guard: Guard {
                status: Some(Status::Unknown),
                has_next: Some(true),
                ..Guard::any()
            },
            template: "Unknown: {reason} {next}",
        },
        ResponseKind {
            name: "unknown",
            acts: &[Act::Refuse],
            guard: Guard {
                status: Some(Status::Unknown),
                has_next: Some(false),
                ..Guard::any()
            },
            template: "Unknown: {reason}",
        },
    ])
    .expect("default catalog guards are pairwise disjoint")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_catalog_is_disjoint_and_total_over_the_context_grid() {
        let catalog = default_catalog();
        let statuses = [Status::Ok, Status::Refused, Status::Unknown];
        let tiers = [
            ResponseTier::Observed,
            ResponseTier::Inferred,
            ResponseTier::Declared,
            ResponseTier::Unknown,
        ];
        let frames = [Frame::Literal, Frame::Service, Frame::Document, Frame::Repair];
        for &intent in ALL_INTENTS {
            for status in statuses {
                for tier in tiers {
                    for has_next in [false, true] {
                        for frame in frames {
                            let ctx = ResponseContext {
                                intent,
                                status,
                                tier,
                                has_next,
                                frame,
                            };
                            let matches: Vec<&str> = catalog
                                .rows()
                                .iter()
                                .filter(|row| row.guard.matches(&ctx))
                                .map(|row| row.name)
                                .collect();
                            assert!(
                                matches.len() <= 1,
                                "overlapping matches for {ctx:?}: {matches:?}"
                            );
                            if status == Status::Ok
                                && tier == ResponseTier::Unknown
                                && !NON_PERSONA.contains(&intent)
                            {
                                assert_eq!(catalog.select(&ctx), Err("no_response_kind"));
                            } else {
                                assert!(catalog.select(&ctx).is_ok(), "{ctx:?}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn an_overlapping_shadowed_row_refuses_at_load_time() {
        let shadowed = ResponseCatalog::new(vec![
            ResponseKind {
                name: "broad",
                acts: &[Act::Inform],
                guard: Guard {
                    status: Some(Status::Ok),
                    ..Guard::any()
                },
                template: "{answer}",
            },
            ResponseKind {
                name: "narrow",
                acts: &[Act::Derive],
                guard: Guard {
                    status: Some(Status::Ok),
                    tier: Some(ResponseTier::Inferred),
                    ..Guard::any()
                },
                template: "Inferred: {answer}",
            },
        ]);
        assert!(shadowed.unwrap_err().starts_with("overlapping_guards"));
    }
}
