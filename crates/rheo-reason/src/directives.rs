//! Inline request directives: explicit inputs appended to a sentence.
//!
//! A directive is `key: value` and runs to the next directive key or the end
//! of the line, so `spatial: portal level: ###|#.# graphics: terminal` yields
//! three independent clauses. Directive text is stripped before form
//! selection: a presentation shape or layout word never selects a form.

pub const KEYS: [&str; 4] = ["graphics:", "spatial:", "level:", "assets:"];

/// All values for one directive key, in request order.
pub fn clauses(request: &str, key: &str) -> Vec<String> {
    let key = key.to_ascii_lowercase();
    let lower = request.to_lowercase();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(hit) = lower[from..].find(&key) {
        let start = from + hit + key.len();
        let rest = &lower[start..];
        let line_end = rest.find('\n').unwrap_or(rest.len());
        let line = &rest[..line_end];
        let mut end = line_end;
        for other in KEYS {
            if other == key {
                continue;
            }
            if let Some(next) = line.find(other) {
                end = end.min(next);
            }
        }
        let clause = request[start..start + end].trim();
        if !clause.is_empty() {
            out.push(clause.to_string());
        }
        from = start + end.max(1);
    }
    out
}

/// The request's planning text: lowercased and stripped of all directives.
pub fn planning_text(request: &str) -> String {
    let lower = request.to_lowercase();
    let mut out = String::new();
    let mut rest = lower.as_str();
    loop {
        let next = KEYS
            .iter()
            .filter_map(|key| rest.find(key).map(|hit| (hit, key.len())))
            .min_by_key(|(hit, _)| *hit);
        let Some((hit, len)) = next else {
            out.push_str(rest);
            break;
        };
        out.push_str(&rest[..hit]);
        let after = &rest[hit + len..];
        let line_end = after.find('\n').unwrap_or(after.len());
        let line = &after[..line_end];
        let mut end = line_end;
        for other in KEYS {
            if let Some(next) = line.find(other) {
                end = end.min(next);
            }
        }
        // Keep the newline that terminates the stripped line.
        rest = &after[end..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directives_split_at_the_next_key() {
        let request = "a 20x30 maze spatial: portal level: ###|#.# graphics: terminal actor=C";
        assert_eq!(clauses(request, "spatial:"), ["portal"]);
        assert_eq!(clauses(request, "level:"), ["###|#.#"]);
        assert_eq!(clauses(request, "graphics:"), ["terminal actor=C"]);
    }

    #[test]
    fn planning_text_drops_every_directive_and_keeps_the_claim() {
        let text = planning_text(
            "a 20x30 maze with ghosts spatial: portal level: ###|#.# graphics: terminal actor=C",
        );
        assert!(text.contains("maze with ghosts"), "{text}");
        assert!(!text.contains("portal"), "{text}");
        assert!(!text.contains("###"), "{text}");
        assert!(!text.contains("actor"), "{text}");
    }
}
