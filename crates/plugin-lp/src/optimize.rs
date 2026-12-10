//! Domain-free natural-language optimization compiler over `rheo-math::spec`.
//!
//! A user does not need to know what linear programming is. One abstract
//! grammar compiles algebraic prompts, multi-sentence resource/allocation
//! prompts, unit-bearing capacity prompts, and document-grounded cutting/making
//! prompts into `rheo_math::spec::Spec`.
//!
//! Zero domain vocabulary is hard-coded: chairs, wheat, oats, servers, shifts,
//! and lumber are all parsed through the same four grammatical roles (goal
//! sense, global constraint, activity flow, and optional document measurement).
//!
//! Soundness:
//! - Incompatible dimensions refuse (`feet` vs `pounds`, `$` vs `€`).
//! - Vague modifiers (`about 10`, `roughly 3`) refuse; explicit ranges
//!   (`10 to 12`, `between 2 and 3`) compile as robust worst-case intervals.
//! - Unconstrained or underspecified prompts abstain (`Unknown`) or fall
//!   through; normal document queries are never captured.

use super::{Dimension as MeasDimension, Measurer};
use rheo_math::exact::{Exact, parse as parse_exact};
use rheo_math::lp::{Relation, Sense};
use rheo_math::spec::{ActivitySpec, Spec, SpecConstraint, SpecSolution, SpecTerm, ValueSpec};
use rheo_math::units::{self, Dimension};
use std::collections::{BTreeMap, BTreeSet};

/// A document row cited when a coefficient came from the attached text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitedMeasurement {
    pub label: String,
    pub value: String,
    pub unit: String,
    pub page: usize,
    pub sentence: String,
}

#[derive(Debug, Clone)]
pub enum Outcome {
    /// Not an optimization prompt; fall through to the document reader.
    NotOptimization,
    /// Solved and checked against every bound and constraint.
    Solved {
        solution: SpecSolution,
        citations: Vec<CitedMeasurement>,
    },
    /// Optimization intent recognized, but a required datum is missing.
    Unknown(String),
    /// Malformed, dimensionally incompatible, vague, or infeasible.
    Refused(String),
}

/// Try to compile and solve an optimization prompt, optionally grounding
/// missing measurements through `measurer`.
pub fn try_solve(prompt: &str, measurer: Option<&dyn Measurer>) -> Outcome {
    if let Some(outcome) = try_algebraic(prompt) {
        return outcome;
    }
    if !looks_like_optimization(prompt) {
        return Outcome::NotOptimization;
    }
    if let Some(vague) = find_vague_number(prompt) {
        return Outcome::Refused(format!(
            "approximate value `{vague}` has no explicit range; give an exact number or an interval like `A to B`"
        ));
    }
    compile_prose(prompt, measurer)
}

/// Conservative gate so ordinary document questions (`Who is possessed most?`,
/// `What is the least common kind?`, `How many times did X happen?`) never
/// enter the optimization compiler.
/// Returns `true` when `(algebraic) || (is_capacity_question(&lower)) || has_digit && goal_cue && count_numbers(&lower) >= 2`.
pub fn looks_like_optimization(prompt: &str) -> bool {
    let lower = prompt.to_lowercase();
    let algebraic = (lower.starts_with("maximize ")
        || lower.starts_with("minimize ")
        || lower.starts_with("maximise ")
        || lower.starts_with("minimise "))
        && (lower.contains("subject to") || lower.contains(" where ") || lower.contains(" given "));
    if algebraic {
        return true;
    }
    let has_digit = lower.chars().any(|ch| ch.is_ascii_digit());
    if !has_digit {
        return false;
    }
    // Single-item capacity/cutting/buying form:
    // "How many [whole] X can I make/cut/buy/fit/build/finish/produce ...?"
    if is_capacity_question(&lower) {
        return true;
    }
    let goal_cue = [
        "maximize",
        "maximise",
        "minimize",
        "minimise",
        "cheapest",
        "least cost",
        "lowest cost",
        "minimum cost",
        "most profit",
        "maximum profit",
        "highest profit",
        "best mix",
        "optimal",
        "how many of each",
        "how much of each",
        "allocate ",
        "split ",
    ]
    .iter()
    .any(|cue| lower.contains(cue));
    if !goal_cue {
        return false;
    }
    // Require at least two numbers so a prose question like "What is the
    // cheapest item on page 4?" does not get captured.
    count_numbers(&lower) >= 2
}

fn is_capacity_question(lower: &str) -> bool {
    let has_how_many = lower.contains("how many ");
    let has_action = [
        " can i make",
        " can we make",
        " can you make",
        " can i cut",
        " can we cut",
        " can i build",
        " can we build",
        " can i buy",
        " can we buy",
        " can i fit",
        " can we fit",
        " can i finish",
        " can we finish",
        " can i produce",
        " can we produce",
        " can i get",
        " can we get",
        " can i pack",
        " can we pack",
    ]
    .iter()
    .any(|phrase| lower.contains(phrase));
    has_how_many && has_action
}

fn count_numbers(text: &str) -> usize {
    let mut count = 0;
    let mut in_num = false;
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            if !in_num {
                count += 1;
                in_num = true;
            }
        } else if ch != '.' {
            in_num = false;
        }
    }
    count
}

/// Detect vague qualifiers before numbers (`about 10`, `roughly 3`,
/// `approximately 5`, `around 12`). Data's rule: refuse, never invent a width.
fn find_vague_number(prompt: &str) -> Option<String> {
    let tokens: Vec<&str> = prompt.split_whitespace().collect();
    for pair in tokens.windows(2) {
        let head = pair[0]
            .trim_matches(|ch: char| !ch.is_alphanumeric())
            .to_lowercase();
        let next = pair[1].trim_matches(|ch: char| !ch.is_alphanumeric() && ch != '$' && ch != '.');
        if matches!(
            head.as_str(),
            "about" | "roughly" | "approximately" | "around" | "circa"
        ) && next.chars().any(|ch| ch.is_ascii_digit())
        {
            return Some(format!("{} {}", pair[0], pair[1]));
        }
    }
    None
}

// ------------------------------------------------------------------ algebraic

fn try_algebraic(prompt: &str) -> Option<Outcome> {
    let trimmed = prompt.trim().trim_end_matches('?').trim();
    let lower = trimmed.to_lowercase();
    let (sense, rest) = if let Some(r) = lower.strip_prefix("maximize ") {
        (Sense::Maximize, r)
    } else if let Some(r) = lower.strip_prefix("maximise ") {
        (Sense::Maximize, r)
    } else if let Some(r) = lower.strip_prefix("minimize ") {
        (Sense::Minimize, r)
    } else {
        (Sense::Minimize, lower.strip_prefix("minimise ")?)
    };
    let (obj_part, constraints_part) = rest
        .split_once(" subject to ")
        .or_else(|| rest.split_once(" where "))
        .or_else(|| rest.split_once(" given "))?;

    let integer = obj_part.contains("integer") || constraints_part.contains("integer");
    let obj_clean = obj_part
        .replace("(integers)", "")
        .replace("(integer)", "")
        .replace("integers", "")
        .replace("integer", "");

    let obj_terms = match parse_linear_expr(&obj_clean) {
        Ok(terms) if !terms.is_empty() => terms,
        Ok(_) => return Some(Outcome::Refused("empty objective expression".to_string())),
        Err(err) => return Some(Outcome::Refused(err)),
    };

    let mut var_names: BTreeSet<String> = obj_terms.keys().cloned().collect();
    let mut constraints: Vec<SpecConstraint> = Vec::new();
    let mut lower_bounds: BTreeMap<String, f64> = BTreeMap::new();
    let mut upper_bounds: BTreeMap<String, f64> = BTreeMap::new();

    for (idx, raw) in constraints_part.split([',', ';']).enumerate() {
        let clause = raw
            .trim()
            .trim_start_matches("and ")
            .replace("(integers)", "")
            .replace("(integer)", "")
            .replace("integers", "")
            .replace("integer", "");
        let clause = clause.trim();
        if clause.is_empty() {
            continue;
        }
        // Handle chained bound `0 <= x <= 5`.
        let parts: Vec<&str> = clause.split("<=").collect();
        if parts.len() == 3 {
            let lo = match parse_exact(parts[0].trim()) {
                Ok(v) => rheo_math::to_f64(&v),
                Err(e) => return Some(Outcome::Refused(e.to_string())),
            };
            let var = parts[1].trim().to_string();
            let hi = match parse_exact(parts[2].trim()) {
                Ok(v) => rheo_math::to_f64(&v),
                Err(e) => return Some(Outcome::Refused(e.to_string())),
            };
            var_names.insert(var.clone());
            lower_bounds.insert(var.clone(), lo);
            upper_bounds.insert(var, hi);
            continue;
        }
        let (lhs_str, relation, rhs_str) = if let Some((l, r)) = clause.split_once("<=") {
            (l, Relation::Le, r)
        } else if let Some((l, r)) = clause.split_once(">=") {
            (l, Relation::Ge, r)
        } else if let Some((l, r)) = clause.split_once("==") {
            (l, Relation::Eq, r)
        } else if let Some((l, r)) = clause.split_once('=') {
            (l, Relation::Eq, r)
        } else {
            return Some(Outcome::Refused(format!(
                "constraint `{clause}` needs `<=`, `>=`, or `==`"
            )));
        };
        let lhs = match parse_linear_expr(lhs_str) {
            Ok(terms) if !terms.is_empty() => terms,
            Ok(_) => return Some(Outcome::Refused(format!("empty constraint `{clause}`"))),
            Err(err) => return Some(Outcome::Refused(err)),
        };
        let rhs = match parse_sum(rhs_str) {
            Ok(v) => v,
            Err(e) => return Some(Outcome::Refused(e)),
        };
        for name in lhs.keys() {
            var_names.insert(name.clone());
        }
        constraints.push(SpecConstraint {
            label: format!("c{}", idx + 1),
            terms: lhs
                .into_iter()
                .map(|(activity, coeff)| SpecTerm {
                    activity,
                    coefficient: ValueSpec::Exact(coeff),
                    unit: None,
                    source: Some("prompt".to_string()),
                })
                .collect(),
            relation,
            rhs: ValueSpec::Exact(rhs),
            unit: None,
            source: Some("prompt".to_string()),
        });
    }

    let activities: Vec<ActivitySpec> = var_names
        .into_iter()
        .map(|name| {
            let obj = obj_terms
                .get(&name)
                .cloned()
                .unwrap_or_else(|| Exact::from_integer(0.into()));
            ActivitySpec {
                min: lower_bounds.get(&name).copied().unwrap_or(0.0),
                max: upper_bounds.get(&name).copied().unwrap_or(1e9),
                integer,
                objective: ValueSpec::Exact(obj),
                objective_unit: None,
                source: Some("prompt".to_string()),
                name,
            }
        })
        .collect();

    let spec = Spec {
        sense,
        objective_label: "objective".to_string(),
        objective_unit: None,
        activities,
        constraints,
    };
    Some(match spec.solve() {
        Ok(solution) => Outcome::Solved {
            solution,
            citations: Vec::new(),
        },
        Err(error) => Outcome::Refused(error.to_string()),
    })
}

/// Parse a linear expression like `3x + 2y - z` or `0.4 * a - 0.6 * b`.
/// A right-hand side is a sum of exact terms: `5 + 6 + 4`. Splitting on `+`
/// is safe because no number form contains one.
fn parse_sum(text: &str) -> Result<Exact, String> {
    let mut total = Exact::from_integer(0.into());
    for part in text.split('+') {
        let piece = part.trim();
        if piece.is_empty() {
            return Err(format!("invalid rhs `{}`", text.trim()));
        }
        total += parse_exact(piece)
            .map_err(|error| format!("invalid rhs `{}`: {error}", text.trim()))?;
    }
    Ok(total)
}

fn parse_linear_expr(input: &str) -> Result<BTreeMap<String, Exact>, String> {
    let mut terms: BTreeMap<String, Exact> = BTreeMap::new();
    let cleaned = input.replace('-', " + -").replace('*', " ");
    for part in cleaned.split('+') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let tokens: Vec<&str> = part.split_whitespace().collect();
        let (coeff, var) = if tokens.len() == 1 {
            split_coeff_var(tokens[0])?
        } else if tokens.len() == 2 {
            let c = parse_exact(tokens[0])
                .map_err(|e| format!("invalid coefficient `{}`: {e}", tokens[0]))?;
            (c, tokens[1].to_string())
        } else {
            return Err(format!("cannot parse linear term `{part}`"));
        };
        if !var
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            || var.chars().next().is_none_or(|ch| ch.is_ascii_digit())
        {
            return Err(format!("invalid variable name `{var}`"));
        }
        let entry = terms
            .entry(var)
            .or_insert_with(|| Exact::from_integer(0.into()));
        *entry += coeff;
    }
    Ok(terms)
}

fn split_coeff_var(token: &str) -> Result<(Exact, String), String> {
    let (neg, body) = match token.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, token),
    };
    let split_at = body
        .find(|ch: char| ch.is_ascii_alphabetic() || ch == '_')
        .ok_or_else(|| format!("expected a variable in `{token}`"))?;
    let num_part = &body[..split_at];
    let var_part = &body[split_at..];
    let mut coeff = if num_part.is_empty() {
        Exact::from_integer(1.into())
    } else {
        parse_exact(num_part).map_err(|e| format!("invalid coefficient `{num_part}`: {e}"))?
    };
    if neg {
        coeff = -coeff;
    }
    Ok((coeff, var_part.to_string()))
}

// ------------------------------------------------------------------ prose

#[derive(Debug, Clone)]
struct ParsedQuantity {
    value: ValueSpec,
    /// Canonical resource key (`"wood"`, `"water"`, `"time"`, `"USD"`, `"cpu"`).
    resource: String,
    /// Physical or currency unit when present (`Some("kg")`, `Some("hours")`, `Some("USD")`).
    unit: Option<String>,
    /// Physical dimension when the unit is a known physical/currency unit.
    dimension: Option<Dimension>,
    /// True when the quantity had an explicit substance (`"of wood"`).
    has_substance: bool,
    /// Optional `per <unit>` qualifier (e.g., `"$200 per acre"`).
    per_unit: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct ActivityBuilder {
    name: String,
    cost: Option<(ValueSpec, Option<String>)>,
    value: Option<(ValueSpec, Option<String>)>,
    consumes: Vec<ParsedQuantity>,
    produces: Vec<ParsedQuantity>,
    cap: Option<f64>,
    per_unit: Option<String>,
}

#[derive(Debug, Clone)]
struct GlobalConstraint {
    relation: Relation,
    quantity: ParsedQuantity,
    /// If set (`allocate 10 acres between wheat and corn`), only these
    /// activities share this resource at 1 unit each.
    shared_by: Vec<String>,
}

fn compile_prose(prompt: &str, measurer: Option<&dyn Measurer>) -> Outcome {
    let lower = prompt.to_lowercase();
    let sense = detect_sense(&lower);
    let clauses = split_clauses(prompt);

    let mut globals: Vec<GlobalConstraint> = Vec::new();
    let mut activities: BTreeMap<String, ActivityBuilder> = BTreeMap::new();
    let mut capacity_target: Option<String> = None;

    for raw_clause in &clauses {
        let clause = raw_clause.trim();
        if clause.is_empty() {
            continue;
        }
        let cl = clause.to_lowercase();

        // Detect "How many [whole] <item> can I make/cut/buy/..."
        if let Some(target) = extract_capacity_target(&cl) {
            capacity_target = Some(target);
            // Also check for inline resource in the same sentence:
            // "How many shelves can I make from 12 feet of lumber"
            for marker in [" from ", " with ", " using ", " out of "] {
                if let Some((_, tail)) = cl.split_once(marker) {
                    for qty in extract_quantities(tail) {
                        globals.push(GlobalConstraint {
                            relation: Relation::Le,
                            quantity: qty,
                            shared_by: Vec::new(),
                        });
                    }
                    break;
                }
            }
            continue;
        }

        // Detect "allocate/split <qty> between <A> and <B>"
        if let Some(alloc) = parse_allocation_clause(&cl) {
            for name in &alloc.shared_by {
                activities
                    .entry(name.clone())
                    .or_insert_with(|| ActivityBuilder {
                        name: name.clone(),
                        ..Default::default()
                    });
            }
            globals.push(alloc);
            continue;
        }

        // Detect per-activity cap: "at most 5 chairs", "up to 10 wheat"
        if let Some((act, cap)) = parse_activity_cap(&cl, &activities)
            && let Some(builder) = activities.get_mut(&act)
        {
            builder.cap = Some(cap);
            continue;
        }

        // Try activity definition clause first when it has an activity verb
        // (`cost`, `earn`, `use`, `need`, `give`, `provide`, ...) with a
        // non-pronoun subject.
        if let Some(builder) = parse_activity_clause(clause) {
            merge_activity(&mut activities, builder);
            continue;
        }

        // Otherwise, try global supply (`<=`), demand (`>=`), or exact (`==`).
        if let Some(found) = parse_global_clause(&cl) {
            globals.extend(found);
        }
    }

    // Re-check per-activity caps against any activities discovered later.
    for raw_clause in &clauses {
        let cl = raw_clause.trim().to_lowercase();
        if let Some((act, cap)) = parse_activity_cap(&cl, &activities)
            && let Some(builder) = activities.get_mut(&act)
        {
            builder.cap = Some(cap);
        }
    }

    // Ensure a capacity target exists as an activity (even when its
    // measurement must be looked up from the attached document!).
    let mut citations: Vec<CitedMeasurement> = Vec::new();
    if let Some(target_raw) = &capacity_target {
        let target_key = units::singularize(target_raw);
        let entry = activities
            .entry(target_key.clone())
            .or_insert_with(|| ActivityBuilder {
                name: target_key.clone(),
                ..Default::default()
            });
        // If the activity has no consumption/cost yet and a document is
        // attached, ground it in the document's measurement!
        if entry.consumes.is_empty() && entry.cost.is_none() {
            if let Some(measurer) = measurer {
                if let Some((qty, cited)) =
                    lookup_document_measurement(measurer, target_raw, &globals)
                {
                    entry.consumes.push(qty);
                    citations.push(cited);
                } else {
                    return Outcome::Unknown(format!(
                        "no attested measurement for `{target_raw}` in the document"
                    ));
                }
            } else {
                return Outcome::Unknown(format!(
                    "missing per-unit requirement for `{target_raw}`"
                ));
            }
        }
    }

    if activities.is_empty() || globals.is_empty() {
        return Outcome::NotOptimization;
    }

    // Determine integrality: explicit `whole`/`integer`, or a countable
    // capacity question ("how many shelves/boards/tables") unless continuous
    // `per <unit>` (like `per acre`) is declared.
    let explicit_integer =
        lower.contains("whole") || lower.contains("integer") || lower.contains("indivisible");
    let any_per_physical = activities.values().any(|a| {
        a.per_unit
            .as_deref()
            .and_then(units::lookup_physical)
            .is_some()
    });
    let integer_default = explicit_integer || (capacity_target.is_some() && !any_per_physical);

    // Reconcile bare physical units (`30 inches`) against a unique substance
    // constraint of the same dimension (`12 feet of lumber`).
    if let Err(reason) = reconcile_substances(&mut activities, &globals) {
        return Outcome::Refused(reason);
    }

    // Build `rheo_math::spec::Spec`.
    let has_explicit_obj = activities.values().any(|a| match sense {
        Sense::Maximize => a.value.is_some(),
        Sense::Minimize => a.cost.is_some(),
    });
    let mut objective_unit: Option<String> = None;
    let mut spec_activities: Vec<ActivitySpec> = Vec::new();
    for activity in activities.values() {
        let (objective, obj_unit) = match sense {
            Sense::Maximize => {
                if let Some((val, unit)) = &activity.value {
                    (val.clone(), unit.clone())
                } else if !has_explicit_obj {
                    // Pure count maximization ("How many shelves can I make?")
                    (ValueSpec::Exact(Exact::from_integer(1.into())), None)
                } else {
                    (ValueSpec::Exact(Exact::from_integer(0.into())), None)
                }
            }
            Sense::Minimize => {
                if let Some((cost, unit)) = &activity.cost {
                    (cost.clone(), unit.clone())
                } else if !has_explicit_obj {
                    (ValueSpec::Exact(Exact::from_integer(1.into())), None)
                } else {
                    return Outcome::Unknown(format!(
                        "missing cost for activity `{}`",
                        activity.name
                    ));
                }
            }
        };
        if objective_unit.is_none() {
            objective_unit = obj_unit.clone();
        }
        spec_activities.push(ActivitySpec {
            name: activity.name.clone(),
            min: 0.0,
            max: activity.cap.unwrap_or(1e9),
            integer: integer_default,
            objective,
            objective_unit: obj_unit,
            source: Some("prompt".to_string()),
        });
    }

    let mut spec_constraints: Vec<SpecConstraint> = Vec::new();
    for global in &globals {
        let mut terms: Vec<SpecTerm> = Vec::new();
        if !global.shared_by.is_empty() {
            // `allocate 10 acres between wheat and corn` -> 1 * wheat + 1 * corn <= 10 acres
            for name in &global.shared_by {
                terms.push(SpecTerm {
                    activity: name.clone(),
                    coefficient: ValueSpec::Exact(Exact::from_integer(1.into())),
                    unit: global.quantity.unit.clone(),
                    source: Some("prompt".to_string()),
                });
            }
        } else {
            for activity in activities.values() {
                let flows: Vec<&ParsedQuantity> = match global.relation {
                    Relation::Le => {
                        let mut list: Vec<&ParsedQuantity> = activity
                            .consumes
                            .iter()
                            .filter(|q| q.resource == global.quantity.resource)
                            .collect();
                        // If maximizing under a currency budget (`I have $50. Each book costs $12`),
                        // `cost` consumes the currency resource!
                        if list.is_empty()
                            && sense == Sense::Maximize
                            && let Some((cost_val, Some(cost_unit))) = &activity.cost
                            && let Some(cu) = units::lookup_physical(cost_unit)
                            && matches!(
                                (&global.quantity.dimension, &cu.dimension),
                                (Some(Dimension::Currency(_)), Dimension::Currency(_))
                            )
                        {
                            terms.push(SpecTerm {
                                activity: activity.name.clone(),
                                coefficient: cost_val.clone(),
                                unit: Some(cost_unit.clone()),
                                source: Some("prompt".to_string()),
                            });
                            continue;
                        }
                        // Single resource: a differently named flow is an
                        // ellipsis only when it carries no unit of its own.
                        // `12 feet of lumber` consuming `30 inches` agrees;
                        // `3 apples` consuming `2 hours` does not.
                        if list.is_empty() && activities.len() == 1 && globals.len() == 1 {
                            list = agreed(&activity.consumes, global);
                            if list.is_empty() && !activity.consumes.is_empty() {
                                return Outcome::Refused(format!(
                                    "dimension mismatch: `{}` is not `{}`",
                                    global.quantity.resource, activity.consumes[0].resource
                                ));
                            }
                        }
                        list
                    }
                    Relation::Ge => {
                        let mut list: Vec<&ParsedQuantity> = activity
                            .produces
                            .iter()
                            .filter(|q| q.resource == global.quantity.resource)
                            .collect();
                        if list.is_empty() && activities.len() == 1 && globals.len() == 1 {
                            list = agreed(&activity.produces, global);
                            if list.is_empty() && !activity.produces.is_empty() {
                                return Outcome::Refused(format!(
                                    "dimension mismatch: `{}` is not `{}`",
                                    global.quantity.resource, activity.produces[0].resource
                                ));
                            }
                        }
                        list
                    }
                    Relation::Eq => activity
                        .consumes
                        .iter()
                        .chain(activity.produces.iter())
                        .filter(|q| q.resource == global.quantity.resource)
                        .collect(),
                };
                for flow in flows {
                    let src = citations
                        .iter()
                        .find(|c| units::singularize(&c.label) == activity.name)
                        .map(|c| format!("p{}: {}", c.page, c.sentence))
                        .or_else(|| Some("prompt".to_string()));
                    terms.push(SpecTerm {
                        activity: activity.name.clone(),
                        coefficient: flow.value.clone(),
                        unit: flow.unit.clone(),
                        source: src,
                    });
                }
            }
        }
        if terms.is_empty() {
            // Check if any activity had an incompatible unit for the same
            // resource or in a single-resource setup; otherwise ignore an
            // unrelated number in prose.
            continue;
        }
        spec_constraints.push(SpecConstraint {
            label: global.quantity.resource.clone(),
            terms,
            relation: global.relation,
            rhs: global.quantity.value.clone(),
            unit: global.quantity.unit.clone(),
            source: Some("prompt".to_string()),
        });
    }

    if spec_constraints.is_empty() {
        return Outcome::Unknown(
            "could not match activity flows to any resource constraint".to_string(),
        );
    }

    let objective_label = match sense {
        Sense::Maximize if !has_explicit_obj => {
            capacity_target.unwrap_or_else(|| "count".to_string())
        }
        Sense::Maximize => "value".to_string(),
        Sense::Minimize => "cost".to_string(),
    };

    let spec = Spec {
        sense,
        objective_label,
        objective_unit,
        activities: spec_activities,
        constraints: spec_constraints,
    };

    match spec.solve() {
        Ok(solution) => Outcome::Solved {
            solution,
            citations,
        },
        Err(error) => Outcome::Refused(error.to_string()),
    }
}

fn detect_sense(lower: &str) -> Sense {
    if [
        "minimize",
        "minimise",
        "cheapest",
        "least cost",
        "lowest cost",
        "minimum cost",
        "fewest",
        "least amount",
    ]
    .iter()
    .any(|cue| lower.contains(cue))
    {
        Sense::Minimize
    } else {
        Sense::Maximize
    }
}

fn split_clauses(prompt: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = prompt.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        let is_sentence_end = matches!(ch, '?' | '!' | ';')
            || (ch == '.' && !chars.get(i + 1).is_some_and(|next| next.is_ascii_digit()));
        if is_sentence_end {
            let trimmed = current.trim();
            if !trimmed.is_empty() {
                push_split_if(&mut out, trimmed);
            }
            current.clear();
        } else {
            current.push(ch);
        }
        i += 1;
    }
    let trimmed = current.trim();
    if !trimmed.is_empty() {
        push_split_if(&mut out, trimmed);
    }
    out
}

/// Split `"How many X can I make from 12 feet if each X needs 30 inches"` on
/// `" if "` so both clauses parse cleanly.
fn push_split_if(out: &mut Vec<String>, clause: &str) {
    let lower = clause.to_lowercase();
    if let Some(at) = lower.find(" if ") {
        let left = clause[..at].trim();
        let right = clause[at + 4..].trim();
        if !left.is_empty() {
            out.push(left.to_string());
        }
        if !right.is_empty() {
            for part in split_top_level_commas(right) {
                out.push(part);
            }
        }
        return;
    }
    out.push(clause.to_string());
}

/// Split `"wheat earns $200..., corn earns $300..., and I have 28000 liters"`
/// on commas ONLY when the following segment starts a new clause (contains a
/// verb or `"i have"` / `"we have"`). Preserves `"3 protein, 4 calories"`.
fn split_top_level_commas(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut acc = String::new();
    for piece in text.split(',') {
        let p = piece.trim();
        let pl = p.to_lowercase();
        let starts_clause = !acc.is_empty()
            && (pl.starts_with("and i have ")
                || pl.starts_with("and we have ")
                || pl.starts_with("i have ")
                || pl.starts_with("we have ")
                || has_activity_verb(&pl));
        if starts_clause {
            out.push(acc.trim().to_string());
            acc = p.trim_start_matches("and ").to_string();
        } else {
            if !acc.is_empty() {
                acc.push_str(", ");
            }
            acc.push_str(p);
        }
    }
    if !acc.trim().is_empty() {
        out.push(acc.trim().to_string());
    }
    out
}

fn has_activity_verb(lower: &str) -> bool {
    let padded = format!(" {lower} ");
    [
        " cost ",
        " costs ",
        " earn ",
        " earns ",
        " profit ",
        " profits ",
        " yield ",
        " yields ",
        " use ",
        " uses ",
        " need ",
        " needs ",
        " require ",
        " requires ",
        " take ",
        " takes ",
        " consume ",
        " consumes ",
        " give ",
        " gives ",
        " provide ",
        " provides ",
        " contain ",
        " contains ",
        " produce ",
        " produces ",
        " supply ",
        " supplies ",
    ]
    .iter()
    .any(|verb| padded.contains(verb))
}

fn extract_capacity_target(lower: &str) -> Option<String> {
    let rest = lower.strip_prefix("how many ").or_else(|| {
        lower
            .find("how many ")
            .map(|at| &lower[at + "how many ".len()..])
    })?;
    let can_at = rest.find(" can ")?;
    let target = rest[..can_at]
        .trim()
        .trim_start_matches("whole ")
        .trim_start_matches("complete ")
        .trim_start_matches("full ")
        .trim();
    if target.is_empty()
        || target.contains("of each")
        || target.contains(" and ")
        || target.split_whitespace().count() > 4
    {
        return None;
    }
    Some(target.to_string())
}

fn parse_allocation_clause(lower: &str) -> Option<GlobalConstraint> {
    let rest = lower
        .strip_prefix("allocate ")
        .or_else(|| lower.strip_prefix("split "))
        .or_else(|| lower.split_once("allocate ").map(|(_, r)| r))
        .or_else(|| lower.split_once("split ").map(|(_, r)| r))?;
    let (qty_part, between_part) = rest.split_once(" between ")?;
    let qty = extract_quantities(qty_part).into_iter().next()?;
    let target_part = between_part
        .split_once(" to ")
        .map(|(l, _)| l)
        .unwrap_or(between_part);
    let names: Vec<String> = target_part
        .split(" and ")
        .flat_map(|chunk| chunk.split(','))
        .map(|chunk| {
            let clean = chunk
                .trim()
                .trim_start_matches("the ")
                .trim_matches(|ch: char| !ch.is_alphanumeric() && ch != ' ');
            units::singularize(clean)
        })
        .filter(|name| !name.is_empty())
        .collect();
    if names.len() < 2 {
        return None;
    }
    let relation = if lower.contains("exactly ") {
        Relation::Eq
    } else {
        Relation::Le
    };
    Some(GlobalConstraint {
        relation,
        quantity: qty,
        shared_by: names,
    })
}

fn parse_activity_cap(
    lower: &str,
    activities: &BTreeMap<String, ActivityBuilder>,
) -> Option<(String, f64)> {
    for cue in ["at most ", "up to ", "no more than ", "maximum of ", "max "] {
        if let Some((_, rest)) = lower.split_once(cue) {
            let words: Vec<&str> = rest.split_whitespace().collect();
            if words.len() >= 2
                && let Ok(num) = parse_exact(words[0])
            {
                let candidate =
                    units::singularize(words[1].trim_matches(|ch: char| !ch.is_alphanumeric()));
                if activities.contains_key(&candidate) {
                    return Some((candidate, rheo_math::to_f64(&num)));
                }
            }
        }
    }
    None
}

fn parse_global_clause(lower: &str) -> Option<Vec<GlobalConstraint>> {
    let relation = if [
        "at least ",
        "get at least ",
        "minimum of ",
        "need at least ",
        "require at least ",
        "i need ",
        "we need ",
        "need ",
        "require ",
        "requires ",
    ]
    .iter()
    .any(|cue| lower.contains(cue))
    {
        Relation::Ge
    } else if lower.contains("exactly ") {
        Relation::Eq
    } else if [
        "i have ",
        "we have ",
        "there are ",
        "there is ",
        "available",
        "budget",
        "at most ",
        "up to ",
        "no more than ",
        "limit ",
        "maximum of ",
        "from ",
    ]
    .iter()
    .any(|cue| lower.contains(cue))
    {
        Relation::Le
    } else {
        return None;
    };

    let quantities = extract_quantities(lower);
    if quantities.is_empty() {
        return None;
    }
    Some(
        quantities
            .into_iter()
            .map(|quantity| GlobalConstraint {
                relation,
                quantity,
                shared_by: Vec::new(),
            })
            .collect(),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VerbRole {
    Cost,
    Value,
    Consume,
    Produce,
}

fn verb_role(word: &str) -> Option<VerbRole> {
    Some(match word {
        "cost" | "costs" => VerbRole::Cost,
        "earn" | "earns" | "profit" | "profits" | "yield" | "yields" | "worth" | "pay" | "pays"
        | "value" | "values" => VerbRole::Value,
        "use" | "uses" | "need" | "needs" | "require" | "requires" | "take" | "takes"
        | "consume" | "consumes" => VerbRole::Consume,
        "give" | "gives" | "provide" | "provides" | "contain" | "contains" | "produce"
        | "produces" | "supply" | "supplies" | "deliver" | "delivers" | "offer" | "offers" => {
            VerbRole::Produce
        }
        _ => return None,
    })
}

fn parse_activity_clause(clause: &str) -> Option<ActivityBuilder> {
    let lower = clause.trim().to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    if words.len() < 3 {
        return None;
    }
    // Find the first activity verb.
    let (first_verb_pos, _) = words.iter().enumerate().find_map(|(i, w)| {
        verb_role(w.trim_matches(|c: char| !c.is_alphabetic())).map(|r| (i, r))
    })?;
    if first_verb_pos == 0 || first_verb_pos > 4 {
        return None;
    }
    let subject_raw = words[..first_verb_pos].join(" ");
    let subject_clean = subject_raw
        .trim_start_matches("and ")
        .trim_start_matches("each ")
        .trim_start_matches("every ")
        .trim_start_matches("one ")
        .trim_start_matches("a ")
        .trim_start_matches("an ")
        .trim_start_matches("the ")
        .trim();
    // Global pronouns / goal openers are not activity names!
    if subject_clean.is_empty()
        || matches!(
            subject_clean,
            "i" | "we" | "you" | "they" | "it" | "there" | "what" | "how" | "budget" | "total"
        )
        || subject_clean.starts_with("what ")
        || subject_clean.starts_with("how ")
        || subject_clean.contains("cheapest")
        || subject_clean.contains("maximize")
        || subject_clean.contains("minimize")
        || subject_clean.chars().any(|c| c.is_ascii_digit())
    {
        return None;
    }

    let name = units::singularize(subject_clean);
    let mut builder = ActivityBuilder {
        name,
        ..Default::default()
    };

    // Walk segments started by each activity verb in the remainder of the clause.
    let tail_words = &words[first_verb_pos..];
    let mut verb_positions: Vec<(usize, VerbRole)> = Vec::new();
    for (i, w) in tail_words.iter().enumerate() {
        let clean_w = w.trim_matches(|c: char| !c.is_alphabetic());
        if let Some(role) = verb_role(clean_w) {
            verb_positions.push((i, role));
        }
    }
    let mut found_any = false;
    for (idx, &(pos, role)) in verb_positions.iter().enumerate() {
        let end = verb_positions
            .get(idx + 1)
            .map(|&(next_pos, _)| next_pos)
            .unwrap_or(tail_words.len());
        let segment = tail_words[pos + 1..end].join(" ");
        let quantities = extract_quantities(&segment);
        if quantities.is_empty() {
            continue;
        }
        found_any = true;
        match role {
            VerbRole::Cost => {
                let q = &quantities[0];
                if builder.per_unit.is_none() {
                    builder.per_unit = q.per_unit.clone();
                }
                builder.cost = Some((q.value.clone(), q.unit.clone()));
            }
            VerbRole::Value => {
                let q = &quantities[0];
                if builder.per_unit.is_none() {
                    builder.per_unit = q.per_unit.clone();
                }
                builder.value = Some((q.value.clone(), q.unit.clone()));
            }
            VerbRole::Consume => {
                for q in quantities {
                    if builder.per_unit.is_none() {
                        builder.per_unit = q.per_unit.clone();
                    }
                    builder.consumes.push(q);
                }
            }
            VerbRole::Produce => {
                for q in quantities {
                    if builder.per_unit.is_none() {
                        builder.per_unit = q.per_unit.clone();
                    }
                    builder.produces.push(q);
                }
            }
        }
    }
    if found_any { Some(builder) } else { None }
}

fn merge_activity(map: &mut BTreeMap<String, ActivityBuilder>, incoming: ActivityBuilder) {
    let entry = map
        .entry(incoming.name.clone())
        .or_insert_with(|| ActivityBuilder {
            name: incoming.name.clone(),
            ..Default::default()
        });
    if incoming.cost.is_some() {
        entry.cost = incoming.cost;
    }
    if incoming.value.is_some() {
        entry.value = incoming.value;
    }
    if incoming.per_unit.is_some() {
        entry.per_unit = incoming.per_unit;
    }
    if incoming.cap.is_some() {
        entry.cap = incoming.cap;
    }
    entry.consumes.extend(incoming.consumes);
    entry.produces.extend(incoming.produces);
}

/// Extract all quantities (numbers, intervals, currencies, physical units,
/// `of <substance>`, or named resources) from a text fragment.
fn extract_quantities(text: &str) -> Vec<ParsedQuantity> {
    let raw_tokens: Vec<&str> = text.split_whitespace().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < raw_tokens.len() {
        let tok = raw_tokens[i].trim_matches(|c: char| matches!(c, ',' | ';' | ':' | '(' | ')'));
        if tok.is_empty() {
            i += 1;
            continue;
        }
        // Check `between A and B`
        if tok == "between"
            && i + 3 < raw_tokens.len()
            && raw_tokens[i + 2] == "and"
            && let (Some((lo, cur1)), Some((hi, cur2))) = (
                parse_num_or_currency(raw_tokens[i + 1]),
                parse_num_or_currency(raw_tokens[i + 3]),
            )
            && let Ok(val) = ValueSpec::interval(lo, hi)
        {
            let currency = cur1.or(cur2);
            let (qty, consumed) = finish_quantity(val, currency, &raw_tokens[i + 4..]);
            out.push(qty);
            i += 4 + consumed;
            continue;
        }

        let Some((num, currency)) = parse_num_or_currency(tok) else {
            i += 1;
            continue;
        };

        // Check `A to B` interval.
        if i + 2 < raw_tokens.len()
            && raw_tokens[i + 1] == "to"
            && let Some((hi, cur2)) = parse_num_or_currency(raw_tokens[i + 2])
            && let Ok(val) = ValueSpec::interval(num.clone(), hi)
        {
            let cur = currency.or(cur2);
            let (qty, consumed) = finish_quantity(val, cur, &raw_tokens[i + 3..]);
            out.push(qty);
            i += 3 + consumed;
            continue;
        }

        let (qty, consumed) =
            finish_quantity(ValueSpec::Exact(num), currency, &raw_tokens[i + 1..]);
        out.push(qty);
        i += 1 + consumed;
    }
    out
}

fn parse_num_or_currency(raw: &str) -> Option<(Exact, Option<&'static str>)> {
    let tok = raw.trim_matches(|c: char| matches!(c, ',' | ';' | ':' | '.' | '?' | '!'));
    if let Some(rest) = tok.strip_prefix('$') {
        return parse_exact(rest).ok().map(|v| (v, Some("$")));
    }
    if let Some(rest) = tok.strip_prefix('€') {
        return parse_exact(rest).ok().map(|v| (v, Some("€")));
    }
    if let Some(rest) = tok.strip_prefix('£') {
        return parse_exact(rest).ok().map(|v| (v, Some("£")));
    }
    parse_exact(tok).ok().map(|v| (v, None))
}

fn finish_quantity(
    value: ValueSpec,
    currency: Option<&'static str>,
    rest: &[&str],
) -> (ParsedQuantity, usize) {
    let clean = |s: &str| {
        s.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '$')
            .to_lowercase()
    };

    if let Some(cur) = currency {
        let unit = units::lookup_physical(cur).expect("currency");
        let (per_unit, extra) = check_per(rest);
        return (
            ParsedQuantity {
                value,
                resource: unit.name.clone(),
                dimension: Some(unit.dimension),
                unit: Some(unit.name),
                has_substance: false,
                per_unit,
            },
            extra,
        );
    }

    // Try two-word physical unit (`board feet`, `sq ft`, `fl oz`, `cubic inches`).
    if rest.len() >= 2 {
        let two = format!("{} {}", clean(rest[0]), clean(rest[1]));
        if let Some(unit) = units::lookup_physical(&two) {
            return attach_substance_or_per(value, unit, rest, 2);
        }
    }

    // Try one-word physical unit (`hours`, `minutes`, `kg`, `g`, `feet`, `inches`, `liters`, `acres`, `gb`, `calories`, `dollars`).
    if let Some(first) = rest.first() {
        let w = clean(first);
        if let Some(unit) = units::lookup_physical(&w) {
            return attach_substance_or_per(value, unit, rest, 1);
        }
        // Named resource (`4 cpu`, `12 coverage`, `3 protein`, `5 chairs`),
        // skipping conjunctions/prepositions/verbs.
        if !w.is_empty() && !is_non_resource_word(&w) {
            let name = units::singularize(&w);
            let (per_unit, extra) = check_per(&rest[1..]);
            return (
                ParsedQuantity {
                    value,
                    resource: name,
                    unit: None,
                    dimension: None,
                    has_substance: true,
                    per_unit,
                },
                1 + extra,
            );
        }
    }

    (
        ParsedQuantity {
            value,
            resource: "unit".to_string(),
            unit: None,
            dimension: None,
            has_substance: false,
            per_unit: None,
        },
        0,
    )
}

fn attach_substance_or_per(
    value: ValueSpec,
    unit: units::Unit,
    rest: &[&str],
    used: usize,
) -> (ParsedQuantity, usize) {
    let tail = &rest[used..];
    let clean = |s: &str| {
        s.trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
    };
    // `kg of wood`, `liters of water`, `g of protein`, `feet of lumber`
    if tail.len() >= 2 && clean(tail[0]) == "of" {
        let sub = clean(tail[1]);
        if !sub.is_empty() && !is_non_resource_word(&sub) {
            let (per_unit, extra) = check_per(&tail[2..]);
            return (
                ParsedQuantity {
                    value,
                    resource: units::singularize(&sub),
                    dimension: Some(unit.dimension),
                    unit: Some(unit.name),
                    has_substance: true,
                    per_unit,
                },
                used + 2 + extra,
            );
        }
    }
    // `3 g protein` (implicit `of` when next word is a noun, not a connector/verb)
    if let Some(next) = tail.first() {
        let sub = clean(next);
        if !sub.is_empty()
            && !is_non_resource_word(&sub)
            && verb_role(&sub).is_none()
            && units::lookup_physical(&sub).is_none()
            && !sub.chars().any(|c| c.is_ascii_digit())
        {
            let (per_unit, extra) = check_per(&tail[1..]);
            return (
                ParsedQuantity {
                    value,
                    resource: units::singularize(&sub),
                    dimension: Some(unit.dimension),
                    unit: Some(unit.name),
                    has_substance: true,
                    per_unit,
                },
                used + 1 + extra,
            );
        }
    }
    let (per_unit, extra) = check_per(tail);
    let resource = match &unit.dimension {
        Dimension::Currency(_) => unit.name.clone(),
        other => other.to_string(),
    };
    (
        ParsedQuantity {
            value,
            resource,
            dimension: Some(unit.dimension),
            unit: Some(unit.name),
            has_substance: false,
            per_unit,
        },
        used + extra,
    )
}

fn check_per(rest: &[&str]) -> (Option<String>, usize) {
    if rest.len() >= 2 && rest[0].eq_ignore_ascii_case("per") {
        let unit = rest[1]
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase();
        if !unit.is_empty() {
            return (Some(unit), 2);
        }
    }
    (None, 0)
}

fn is_non_resource_word(word: &str) -> bool {
    matches!(
        word,
        "and"
            | "or"
            | "to"
            | "for"
            | "from"
            | "with"
            | "without"
            | "of"
            | "in"
            | "on"
            | "at"
            | "by"
            | "per"
            | "if"
            | "when"
            | "where"
            | "that"
            | "which"
            | "between"
            | "available"
            | "total"
            | "each"
            | "every"
            | "whole"
            | "integer"
            | "integers"
            | "maximize"
            | "minimize"
            | "is"
            | "are"
            | "was"
            | "were"
            | "be"
            | "can"
            | "will"
            | "would"
            | "should"
            | "i"
            | "we"
            | "you"
            | "the"
            | "a"
            | "an"
            | "not"
            | "no"
            | "more"
            | "less"
            | "than"
            | "most"
            | "least"
    )
}

/// Bind bare physical flows (`30 inches`) to a unique substance constraint of
/// the same physical dimension (`12 feet of lumber`), refusing if ambiguous.
fn reconcile_substances(
    activities: &mut BTreeMap<String, ActivityBuilder>,
    globals: &[GlobalConstraint],
) -> Result<(), String> {
    let mut by_dim: BTreeMap<Dimension, BTreeSet<String>> = BTreeMap::new();
    for g in globals {
        if let Some(dim) = &g.quantity.dimension {
            by_dim
                .entry(dim.clone())
                .or_default()
                .insert(g.quantity.resource.clone());
        }
    }
    for activity in activities.values_mut() {
        for flow in activity
            .consumes
            .iter_mut()
            .chain(activity.produces.iter_mut())
        {
            if !flow.has_substance
                && let Some(dim) = &flow.dimension
                && let Some(targets) = by_dim.get(dim)
            {
                if targets.len() == 1 {
                    let only = targets.iter().next().expect("one");
                    flow.resource = only.clone();
                } else if targets.len() > 1 && !targets.contains(&flow.resource) {
                    let list = targets.iter().cloned().collect::<Vec<_>>().join(", ");
                    return Err(format!(
                        "ambiguous {} flow in `{}`: matches multiple resources ({list})",
                        dim, activity.name
                    ));
                }
            }
        }
    }
    Ok(())
}

/// A bare number inherits the global's dimension; a named unit or a named
/// resource must match it. `12 feet of lumber` consuming `30 inches` agrees,
/// `3 apples` consuming `2 hours` does not, and `100 hours` consuming a bare
/// `2` is an ellipsis.
fn agreed<'a>(flows: &'a [ParsedQuantity], global: &GlobalConstraint) -> Vec<&'a ParsedQuantity> {
    flows
        .iter()
        .filter(|flow| {
            flow.dimension == global.quantity.dimension
                || (flow.dimension.is_none() && !flow.has_substance)
        })
        .collect()
}

/// Ground a missing activity requirement through the caller's measurer.
/// Tries dimensions compatible with the global constraint.
fn lookup_document_measurement(
    measurer: &dyn Measurer,
    subject: &str,
    globals: &[GlobalConstraint],
) -> Option<(ParsedQuantity, CitedMeasurement)> {
    let target_dim = globals.iter().find_map(|g| g.quantity.dimension.clone());
    let dims: &[MeasDimension] = match target_dim {
        Some(Dimension::Mass) => &[MeasDimension::Heavy],
        _ => &[
            MeasDimension::Long,
            MeasDimension::Wide,
            MeasDimension::High,
            MeasDimension::Large,
        ],
    };
    for &dim in dims {
        if let Some(found) = measurer.find(subject, dim)
            && let Ok(val) = parse_exact(&found.value)
        {
            let unit = units::resolve(&found.unit);
            let qty = ParsedQuantity {
                value: ValueSpec::Exact(val),
                resource: unit.dimension.to_string(),
                dimension: Some(unit.dimension),
                unit: Some(unit.name),
                has_substance: false,
                per_unit: None,
            };
            let cited = CitedMeasurement {
                label: subject.to_string(),
                value: found.value,
                unit: found.unit,
                page: found.page,
                sentence: found.sentence,
            };
            return Some((qty, cited));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn val(sol: &SpecSolution, name: &str) -> f64 {
        sol.values
            .iter()
            .find(|(n, _, _)| n == name)
            .map(|(_, v, _)| *v)
            .unwrap_or(0.0)
    }

    #[test]
    fn algebraic_prompt_solves() {
        let out = try_solve(
            "Maximize 3x + 2y subject to x + y <= 4, x <= 2, y <= 3",
            None,
        );
        let Outcome::Solved { solution, .. } = out else {
            panic!("expected solved, got {out:?}");
        };
        assert!((solution.objective - 10.0).abs() < 1e-6);
        assert!((val(&solution, "x") - 2.0).abs() < 1e-6);
        assert!((val(&solution, "y") - 2.0).abs() < 1e-6);
    }

    #[test]
    fn unit_converting_capacity_prompt_solves() {
        let out = try_solve(
            "I have 12 feet of lumber. Each shelf needs 30 inches. How many shelves can I make?",
            None,
        );
        let Outcome::Solved { solution, .. } = out else {
            panic!("expected solved, got {out:?}");
        };
        assert_eq!(solution.objective, 4.0);
        assert_eq!(val(&solution, "shelf"), 4.0);
        assert!(
            solution
                .conversions
                .iter()
                .any(|c| c.to_string() == "12 feet = 144 inches")
        );
    }

    #[test]
    fn workshop_diet_farm_cloud_all_use_one_abstract_grammar() {
        // Workshop (hours + kg)
        let out = try_solve(
            "I have 100 hours and 80 kg of wood. Chairs earn $40 and use 2 hours and 1 kg of wood. Tables earn $30 and use 1 hour and 2 kg of wood. How many whole chairs and tables maximize profit?",
            None,
        );
        let Outcome::Solved { solution, .. } = out else {
            panic!("workshop failed: {out:?}");
        };
        assert!((solution.objective - 2200.0).abs() < 1e-6);
        assert_eq!(val(&solution, "chair"), 40.0);
        assert_eq!(val(&solution, "table"), 20.0);

        // Diet (min cost, g of protein + calories)
        let out = try_solve(
            "What is the cheapest way to get at least 12 g of protein and 5000 calories? Oats cost $2 and give 3 g of protein and 1000 calories. Beans cost $3 and give 2 g of protein and 1000 calories.",
            None,
        );
        let Outcome::Solved { solution, .. } = out else {
            panic!("diet failed: {out:?}");
        };
        assert!((solution.objective - 10.0).abs() < 1e-6);
        assert!((val(&solution, "oat") - 5.0).abs() < 1e-6);

        // Farm (allocate acres + liters of water, max profit)
        let out = try_solve(
            "Allocate 10 acres between wheat and corn to maximize profit. We have 28000 liters of water. Wheat earns $200 per acre and uses 2000 liters of water. Corn earns $300 per acre and uses 4000 liters of water.",
            None,
        );
        let Outcome::Solved { solution, .. } = out else {
            panic!("farm failed: {out:?}");
        };
        assert!((solution.objective - 2400.0).abs() < 1e-6);
        assert!((val(&solution, "wheat") - 6.0).abs() < 1e-6);
        assert!((val(&solution, "corn") - 4.0).abs() < 1e-6);

        // Cloud sizing (integer min cost, cpu + gb)
        let out = try_solve(
            "What is the cheapest way to get at least 24 cpu and 32 gb? Small nodes cost $5 and provide 4 cpu and 8 gb. Large nodes cost $12 and provide 12 cpu and 16 gb. Use whole nodes.",
            None,
        );
        let Outcome::Solved { solution, .. } = out else {
            panic!("cloud failed: {out:?}");
        };
        assert_eq!(solution.objective, 24.0);
        assert_eq!(val(&solution, "large_node"), 2.0);
        assert_eq!(val(&solution, "small_node"), 0.0);
    }

    #[test]
    fn robust_interval_and_refusals() {
        let out = try_solve(
            "I have 10 to 12 hours. Each task takes 2 to 3 hours. How many whole tasks can I finish?",
            None,
        );
        let Outcome::Solved { solution, .. } = out else {
            panic!("robust failed: {out:?}");
        };
        assert!(solution.robust);
        assert_eq!(solution.objective, 3.0);

        // Vague number refuses.
        assert!(matches!(
            try_solve(
                "I have about 10 hours. Each task takes 2 hours. How many tasks can I finish?",
                None
            ),
            Outcome::Refused(_)
        ));

        // Incompatible dimensions refuse.
        assert!(matches!(
            try_solve(
                "I have 12 feet of lumber. Each shelf needs 5 pounds. How many shelves can I make?",
                None
            ),
            Outcome::Refused(_)
        ));

        // Document queries fall through.
        assert!(matches!(
            try_solve("Who is possessed most?", None),
            Outcome::NotOptimization
        ));
        assert!(matches!(
            try_solve("How many times did Duncan die?", None),
            Outcome::NotOptimization
        ));
    }

    #[test]
    fn the_optimization_gate_admits_goals_and_rejects_document_queries() {
        assert!(looks_like_optimization(
            "maximize 3x + 2y subject to x + y <= 4"
        ));
        assert!(looks_like_optimization(
            "I have 12 feet of lumber. How many shelves can I make?"
        ));
        assert!(!looks_like_optimization("Who is possessed most?"));
        assert!(!looks_like_optimization("How many times did Duncan die?"));
    }
}
