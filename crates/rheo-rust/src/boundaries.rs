//! The operation's meaning at a call site, in Rust syntax.
//!
//! A function's guard is not its body's private detail: when callers pass
//! constants, the guard is instantiated, and the operation's meaning includes
//! those values. This adapter reads the syntax only — which parameter a guard
//! constrains, and which literal a caller passes in that position. The
//! comparison is the engine's exact law (`guard_satisfied`).
//!
//! Named boundaries of this slice, each a refusal rather than a guess: one
//! guard per parameter (a second guard is a composition not yet modelled); a
//! call split across lines; a method call (`x.below(…)`); a generic signature
//! whose comma list is not param-shaped; a non-numeric argument; and a named
//! bound, which the engine refuses because it has no exact value.

use rheo_reason::adapter::{GuardOp, guard_implies, guard_satisfied};

/// Which region a guard admits. An `assert!` requires its condition; an `if`
/// whose arm exits (`return`/`continue`/`break` on the next line) admits the
/// complement. A branch that neither asserts nor exits is not a domain
/// restriction, and the slice refuses it by shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardShape {
    Requires,
    EarlyExit,
}

/// One parameter a function guards, with the guard's exact bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guarded {
    pub file: String,
    pub function: String,
    pub parameter: String,
    /// Position in the parameter list: the call argument that instantiates it.
    pub index: usize,
    pub op: GuardOp,
    pub bound: String,
    pub shape: GuardShape,
    pub line: usize,
}

/// Which side of the guard a literal call lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    /// Inside the guard's condition.
    Condition,
    /// Outside it: the early-exit arm, or the region an assert excludes.
    Other,
}

/// One literal a caller passes in the guarded position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallValue {
    pub file: String,
    pub line: usize,
    pub value: String,
    pub region: Region,
}

/// A call whose argument an enclosing condition constrains: what the caller
/// guarantees at the call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guarantee {
    pub file: String,
    pub line: usize,
    pub argument: String,
    pub op: GuardOp,
    pub bound: String,
    /// Does the caller's guard imply the callee's? `None` when a bound is named.
    pub implies: Option<bool>,
}

/// The operation's meaning in context: the guard, the values it receives, and
/// what its callers guarantee.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundaryUse {
    pub guarded: Guarded,
    pub calls: Vec<CallValue>,
    pub guarantees: Vec<Guarantee>,
}

impl BoundaryUse {
    /// A call outside an `assert!` precondition is a finding. An early-exit
    /// guard is a branch the function *handles*, not a domain it excludes, so
    /// its outside calls are context, never violations: `avgdl_drift(0.0)` is a
    /// defined case, not a broken call.
    pub fn violating(&self) -> impl Iterator<Item = &CallValue> {
        let required = self.guarded.shape == GuardShape::Requires;
        self.calls
            .iter()
            .filter(move |call| required && call.region == Region::Other)
    }

    /// The calls that take the early-exit arm: the ones that satisfy a branch
    /// guard's condition.
    pub fn takes_exit(&self) -> impl Iterator<Item = &CallValue> {
        let branch = self.guarded.shape == GuardShape::EarlyExit;
        self.calls
            .iter()
            .filter(move |call| branch && call.region == Region::Condition)
    }
}

/// Read guarded parameters from named sources, then every literal call that
/// instantiates one. Sources are `(path, text)`; a caller and its callee may be
/// in different files.
pub fn boundary_uses(files: &[(String, String)]) -> Vec<BoundaryUse> {
    let mut guarded = Vec::new();
    for (file, text) in files {
        guarded.extend(fn_guards(file, text));
    }
    guarded.sort_by(|a, b| (&a.file, &a.function, a.index).cmp(&(&b.file, &b.function, b.index)));
    let mut uses = Vec::new();
    for guard in guarded {
        let calls = call_values(files, &guard);
        let guarantees = caller_guarantees(files, &guard);
        uses.push(BoundaryUse {
            guarded: guard,
            calls,
            guarantees,
        });
    }
    uses
}

/// The first guard on each parameter of each function in one source.
fn fn_guards(file: &str, text: &str) -> Vec<Guarded> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<Guarded> = Vec::new();
    for at in 0..lines.len() {
        let Some((name, params)) = signature(&lines, at) else {
            continue;
        };
        let Some(end) = body_end(&lines, at) else {
            continue;
        };
        for (index, parameter) in params.iter().enumerate() {
            for at_line in (at + 1)..=end.min(lines.len() - 1) {
                if let Some((op, bound, shape)) = guard_on(&lines, at_line, parameter) {
                    // One guard per parameter; a second is a composition.
                    if out
                        .iter()
                        .any(|g| g.function == name && g.parameter == *parameter)
                    {
                        break;
                    }
                    out.push(Guarded {
                        file: file.to_string(),
                        function: name.clone(),
                        parameter: parameter.clone(),
                        index,
                        op,
                        bound,
                        shape,
                        line: at_line + 1,
                    });
                    break;
                }
            }
        }
    }
    out
}

/// A `fn name(params…)` header: the name and the parameter identifiers.
fn signature(lines: &[&str], at: usize) -> Option<(String, Vec<String>)> {
    let line = lines[at];
    let start = line.find("fn ")?;
    let rest = &line[start + 3..];
    let name_end = rest
        .find(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
        .unwrap_or(rest.len());
    let name = rest[..name_end].to_string();
    if name.is_empty() {
        return None;
    }
    let open = line[start..].find('(')? + start;
    let close = matching(line, open, '(', ')')?;
    let inner = &line[open + 1..close];
    let mut params = Vec::new();
    for chunk in inner.split(',') {
        let head = chunk.split(':').next().unwrap_or("").trim();
        let head = head.trim_start_matches("mut ").trim();
        if head.starts_with('&') || head.starts_with("self") {
            // A receiver is not a value parameter; a reference has no literal.
            params.push(String::new());
            continue;
        }
        let ident: String = head
            .chars()
            .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
            .collect();
        params.push(ident);
    }
    Some((name, params))
}

/// The index of the line closing the function's body.
fn body_end(lines: &[&str], at: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut started = false;
    for (offset, line) in lines.iter().enumerate().skip(at).take(400) {
        depth += line.matches('{').count() as i32;
        depth -= line.matches('}').count() as i32;
        started |= line.contains('{');
        if started && depth <= 0 {
            return Some(offset);
        }
    }
    None
}

/// `<param> <op> <number>` after `if ` or inside an `assert!`, with the region
/// the guard admits.
fn guard_on(lines: &[&str], at: usize, parameter: &str) -> Option<(GuardOp, String, GuardShape)> {
    let text = lines.get(at)?.trim();
    let (condition, shape) = if let Some(rest) = text.strip_prefix("if ") {
        let exits = lines
            .iter()
            .skip(at + 1)
            .find(|line| !line.trim().is_empty())
            .is_some_and(|line| {
                let line = line.trim_start();
                line.starts_with("return")
                    || line.starts_with("continue")
                    || line.starts_with("break")
            });
        if !exits {
            return None;
        }
        (rest, GuardShape::EarlyExit)
    } else {
        let rest = text
            .strip_prefix("debug_assert!(")
            .or_else(|| text.strip_prefix("assert!("))?;
        (rest, GuardShape::Requires)
    };
    let mut words = condition.split_whitespace();
    if words.next()? != parameter {
        return None;
    }
    let op = match words.next()? {
        ">=" => GuardOp::Ge,
        ">" => GuardOp::Gt,
        "<=" => GuardOp::Le,
        "<" => GuardOp::Lt,
        _ => return None,
    };
    let bound = words
        .next()?
        .trim_matches(|ch: char| matches!(ch, ')' | ',' | ';' | '{' | '&' | '|'));
    if bound.is_empty() {
        return None;
    }
    Some((op, bound.to_string(), shape))
}

/// Every same-file literal call of `guard.function` at the guarded position.
fn call_values(files: &[(String, String)], guard: &Guarded) -> Vec<CallValue> {
    let mut out = Vec::new();
    let call = format!("{}(", guard.function);
    for (file, text) in files {
        for (at, line) in text.lines().enumerate() {
            let Some(start) = line.find(&call) else {
                continue;
            };
            // A method call has a receiver: `x.below(` is a different target.
            if start > 0 && line.as_bytes()[start - 1] == b'.' {
                continue;
            }
            let open = start + call.len() - 1;
            let Some(close) = matching(line, open, '(', ')') else {
                continue;
            };
            let args = split_arguments(&line[open + 1..close]);
            let Some(value) = args.get(guard.index) else {
                continue;
            };
            let value = value.trim();
            if value.is_empty()
                || !value
                    .chars()
                    .all(|ch| ch.is_ascii_digit() || "._-".contains(ch))
            {
                continue;
            }
            let Some(admitted) = guard_satisfied(value, guard.op, &guard.bound) else {
                continue;
            };
            // An `assert!` admits its condition; an early exit handles the
            // other side as its own arm. The region names the side, not a
            // verdict.
            let region = if admitted {
                Region::Condition
            } else {
                Region::Other
            };
            out.push(CallValue {
                file: file.clone(),
                line: at + 1,
                value: value.replace('_', ""),
                region,
            });
        }
    }
    out
}

/// The condition a caller states on the argument it passes, when the call sits
/// inside an `if` block of the caller. A caller guard that implies the callee's
/// is a proof; one that does not is a possible violation; a named bound refuses.
fn caller_guarantees(files: &[(String, String)], guard: &Guarded) -> Vec<Guarantee> {
    let call = format!("{}(", guard.function);
    let mut out = Vec::new();
    for (file, text) in files {
        let lines: Vec<&str> = text.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            let Some(start) = line.find(&call) else {
                continue;
            };
            if start > 0 && line.as_bytes()[start - 1] == b'.' {
                continue;
            }
            let open = start + call.len() - 1;
            let Some(close) = matching(line, open, '(', ')') else {
                continue;
            };
            let args = split_arguments(&line[open + 1..close]);
            let Some(argument) = args.get(guard.index).map(|arg| arg.trim()) else {
                continue;
            };
            if argument.is_empty() || !argument.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
            {
                continue;
            }
            // The nearest enclosing condition, within a bounded look-back.
            let mut found = None;
            for back in (at.saturating_sub(20)..at).rev() {
                let candidate = lines[back].trim();
                if let Some((op, bound)) = condition_on(candidate, argument) {
                    found = Some((back, op, bound));
                    break;
                }
            }
            let Some((back, op, bound)) = found else {
                continue;
            };
            let implies = guard_implies(
                &rheo_reason::adapter::Guard {
                    op,
                    bound: bound.clone(),
                },
                &rheo_reason::adapter::Guard {
                    op: guard.op,
                    bound: guard.bound.clone(),
                },
            );
            out.push(Guarantee {
                file: file.clone(),
                line: back + 1,
                argument: argument.to_string(),
                op,
                bound,
                implies,
            });
        }
    }
    out
}

/// `<name> <op> <number>` after `if `, without a shape requirement.
fn condition_on(text: &str, name: &str) -> Option<(GuardOp, String)> {
    let rest = text.strip_prefix("if ")?;
    let mut words = rest.split_whitespace();
    if words.next()? != name {
        return None;
    }
    let op = match words.next()? {
        ">=" => GuardOp::Ge,
        ">" => GuardOp::Gt,
        "<=" => GuardOp::Le,
        "<" => GuardOp::Lt,
        _ => return None,
    };
    let bound = words
        .next()?
        .trim_matches(|ch: char| matches!(ch, ')' | ',' | ';' | '{' | '&' | '|'));
    if bound.is_empty() {
        return None;
    }
    Some((op, bound.to_string()))
}

fn split_arguments(inner: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (at, ch) in inner.char_indices() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                out.push(&inner[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    out.push(&inner[start..]);
    out
}

fn matching(text: &str, open: usize, opener: char, closer: char) -> Option<usize> {
    let mut depth = 0i32;
    for (at, ch) in text.char_indices().skip(open) {
        if ch == opener {
            depth += 1;
        } else if ch == closer {
            depth -= 1;
            if depth == 0 {
                return Some(at);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sources(lib: &str, caller: &str) -> Vec<(String, String)> {
        vec![
            ("src/lib.rs".to_string(), lib.to_string()),
            ("src/main.rs".to_string(), caller.to_string()),
        ]
    }

    #[test]
    fn a_guarded_parameter_and_its_call_values_are_one_meaning() {
        let lib = "\
pub fn below(bound: i32) -> bool {
    if bound <= 1 {
        return false;
    }
    true
}
";
        let caller = "\
fn main() {
    let a = below(0);
    let b = below(2);
}
";
        let uses = boundary_uses(&sources(lib, caller));
        assert_eq!(uses.len(), 1, "{uses:?}");
        let use_ = &uses[0];
        assert_eq!(use_.guarded.function, "below");
        assert_eq!(use_.guarded.parameter, "bound");
        assert_eq!(use_.guarded.op, GuardOp::Le);
        assert_eq!(use_.guarded.bound, "1");
        let calls: Vec<(&str, Region)> = use_
            .calls
            .iter()
            .map(|call| (call.value.as_str(), call.region))
            .collect();
        assert_eq!(calls, vec![("0", Region::Condition), ("2", Region::Other)]);
        // An early exit handles its arm; it does not exclude a caller.
        assert_eq!(use_.violating().count(), 0);
        assert_eq!(use_.takes_exit().count(), 1);
        // Two citations: the guard's line and the call's line.
        assert_eq!(use_.guarded.line, 2);
        assert_eq!(use_.takes_exit().next().map(|call| call.line), Some(2));
    }

    #[test]
    fn an_assert_guard_is_read_and_the_boundary_is_exact() {
        let lib = "\
pub fn hundred(value: u32) -> u32 {
    debug_assert!(value < 10_000);
    value / 100
}
";
        let caller = "\
fn go() {
    hundred(9_999);
    hundred(10_000);
}
";
        let uses = boundary_uses(&sources(lib, caller));
        let calls: Vec<(&str, Region)> = uses[0]
            .calls
            .iter()
            .map(|call| (call.value.as_str(), call.region))
            .collect();
        assert_eq!(
            calls,
            vec![("9999", Region::Condition), ("10000", Region::Other)]
        );
        // An assert is a precondition, so the outside call is a finding.
        assert_eq!(uses[0].violating().count(), 1);
    }

    #[test]
    fn the_guarded_position_is_the_argument_that_is_read() {
        let lib = "\
pub fn window(low: i32, high: i32) -> bool {
    if high <= 1 {
        return false;
    }
    true
}
";
        let caller = "\
fn go() {
    window(0, 5);
    window(5, 0);
}
";
        let uses = boundary_uses(&sources(lib, caller));
        assert_eq!(uses.len(), 1);
        assert_eq!(uses[0].guarded.parameter, "high");
        assert_eq!(uses[0].guarded.index, 1);
        let calls: Vec<(&str, Region)> = uses[0]
            .calls
            .iter()
            .map(|call| (call.value.as_str(), call.region))
            .collect();
        assert_eq!(calls, vec![("5", Region::Other), ("0", Region::Condition)]);
    }

    /// The live census: how much operation meaning this slice can read on a
    /// real tree. Not a gate; run with `--ignored --nocapture`.
    #[test]
    #[ignore]
    fn the_boundary_census_over_the_workspace() {
        let root = std::path::Path::new("../../crates");
        let mut files = Vec::new();
        fn walk(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                let text = path.to_string_lossy();
                if path.is_dir() {
                    if text.ends_with("/target") || text.ends_with("/tests") {
                        continue;
                    }
                    walk(&path, out);
                } else if text.ends_with(".rs")
                    && !text.ends_with("_test.rs")
                    && let Ok(source) = std::fs::read_to_string(&path)
                {
                    out.push((text.to_string(), source));
                }
            }
        }
        walk(root, &mut files);
        let uses = boundary_uses(&files);
        let guarded = uses.len();
        let instantiated = uses.iter().filter(|use_| !use_.calls.is_empty()).count();
        let violating: usize = uses.iter().map(|use_| use_.violating().count()).sum();
        let guarantees: Vec<&Guarantee> = uses
            .iter()
            .flat_map(|use_| use_.guarantees.iter())
            .collect();
        let proved = guarantees
            .iter()
            .filter(|g| g.implies == Some(true))
            .count();
        let weak = guarantees
            .iter()
            .filter(|g| g.implies == Some(false))
            .count();
        let refused = guarantees.iter().filter(|g| g.implies.is_none()).count();
        eprintln!(
            "BOUNDARY files={} guarded={} instantiated={} violating={} guarantees={} proved={} weak={} refused={}",
            files.len(),
            guarded,
            instantiated,
            violating,
            guarantees.len(),
            proved,
            weak,
            refused
        );
        for g in guarantees.iter().take(10) {
            eprintln!(
                "  guarantee {}:{} {} {} {} implies={:?}",
                g.file,
                g.line,
                g.argument,
                g.op.text(),
                g.bound,
                g.implies
            );
        }
        for use_ in uses.iter().filter(|use_| !use_.calls.is_empty()).take(12) {
            let g = &use_.guarded;
            eprintln!(
                "  {}::{} [{} {}] at {}:{}  calls={:?}",
                g.function,
                g.parameter,
                g.op.text(),
                g.bound,
                g.file,
                g.line,
                use_.calls
                    .iter()
                    .map(|call| {
                        format!(
                            "{}{}",
                            call.value,
                            if call.region == Region::Other {
                                "!"
                            } else {
                                ""
                            }
                        )
                    })
                    .collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn a_method_call_and_a_named_argument_are_refused() {
        let lib = "\
pub fn below(bound: i32) -> bool {
    if bound <= 1 {
        return false;
    }
    true
}
";
        let caller = "\
fn go(x: i32, n: i32) {
    x.below(0);
    below(n);
}
";
        let uses = boundary_uses(&sources(lib, caller));
        assert!(uses[0].calls.is_empty(), "{:?}", uses[0].calls);
    }

    #[test]
    fn a_caller_guard_that_implies_the_callee_is_a_guarantee() {
        let lib = "\
pub fn cleave(energy: f64) -> bool {
    assert!(energy > 1.75);
    energy >= 1.8
}
";
        let caller = "\
fn go(energy: f64) {
    if energy >= 1.8 {
        cleave(energy);
    }
}
";
        let uses = boundary_uses(&sources(lib, caller));
        assert_eq!(uses.len(), 1, "{uses:?}");
        let guarantees = &uses[0].guarantees;
        assert_eq!(guarantees.len(), 1, "{guarantees:?}");
        assert_eq!(guarantees[0].implies, Some(true));
        assert_eq!(guarantees[0].bound, "1.8");
        // A weaker caller guard does not guarantee the callee's.
        let weak = "\
fn go(energy: f64) {
    if energy >= 1.7 {
        cleave(energy);
    }
}
";
        let uses = boundary_uses(&sources(lib, weak));
        assert_eq!(uses[0].guarantees[0].implies, Some(false));
    }
}
