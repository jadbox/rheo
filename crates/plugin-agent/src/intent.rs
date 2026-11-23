//! Deterministic intent parser for the project-setup slice.
//!
//! This is not general natural-language understanding. It recognizes a small
//! set of task phrasings and extracts a project name. Unknown phrasing refuses;
//! a missing name asks for one.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanRequest {
    pub goal: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntentError {
    MissingName,
    Unknown,
    BadName(String),
}

pub fn parse(text: &str) -> Result<PlanRequest, IntentError> {
    let lower = text.to_lowercase();
    if !lower.contains("rust")
        || !(lower.contains("project") || lower.contains("crate") || lower.contains("folder"))
    {
        return Err(IntentError::Unknown);
    }
    let goal = if lower.contains("run") || lower.contains("execute") {
        "run_rust_project"
    } else {
        "init_rust_project"
    };
    let name = if let Some(start) = lower.find('"') {
        let rest = &text[start + 1..];
        let end = rest.find('"').ok_or(IntentError::Unknown)?;
        rest[..end].to_string()
    } else if let Some(start) = lower.find("called ").or_else(|| lower.find("named ")) {
        let rest = text[start..].split_whitespace().nth(1).unwrap_or("");
        if rest.contains('/') || rest.contains('\\') || rest.contains("..") {
            return Err(IntentError::BadName(rest.to_string()));
        }
        rest.trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
            .to_string()
    } else if lower.contains("hello world") || lower.contains("hello-world") {
        "hello_world".to_string()
    } else {
        return Err(IntentError::MissingName);
    };
    if name.is_empty()
        || name.starts_with('-')
        || !name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
    {
        return Err(IntentError::BadName(name));
    }
    Ok(PlanRequest {
        goal: goal.to_string(),
        name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_world_request() {
        let request = parse(
            "write a bash command that initializes a new folder for a hello world Rust project",
        )
        .unwrap();
        assert_eq!(request.goal, "init_rust_project");
        assert_eq!(request.name, "hello_world");
    }

    #[test]
    fn named_run_request() {
        let request = parse("run a rust project called demo").unwrap();
        assert_eq!(request.goal, "run_rust_project");
        assert_eq!(request.name, "demo");
    }

    #[test]
    fn known_phrasings_map_to_the_same_request() {
        let cases = [
            (
                "write a bash command that initializes a new folder for a hello world Rust project",
                "init_rust_project",
                "hello_world",
            ),
            (
                "create a hello world rust project",
                "init_rust_project",
                "hello_world",
            ),
            (
                "make a rust project called demo",
                "init_rust_project",
                "demo",
            ),
            (
                "make a rust project called my-crate",
                "init_rust_project",
                "my-crate",
            ),
            (
                "make a rust project called \"my_app\"",
                "init_rust_project",
                "my_app",
            ),
            ("hello world rust crate", "init_rust_project", "hello_world"),
            ("run a rust project called demo", "run_rust_project", "demo"),
            (
                "execute a rust project named app",
                "run_rust_project",
                "app",
            ),
            (
                "run hello world rust folder",
                "run_rust_project",
                "hello_world",
            ),
            (
                "make a Rust project called demo",
                "init_rust_project",
                "demo",
            ),
        ];
        for (text, goal, name) in cases {
            let request = parse(text).unwrap_or_else(|error| panic!("{text}: {error:?}"));
            assert_eq!(request.goal, goal, "{text}");
            assert_eq!(request.name, name, "{text}");
        }
    }

    #[test]
    fn missing_name_and_unknown_refuse() {
        assert_eq!(parse("make a rust project"), Err(IntentError::MissingName));
        assert_eq!(parse("make a python project"), Err(IntentError::Unknown));
        assert!(matches!(
            parse("make a rust project called ../bad"),
            Err(IntentError::BadName(_))
        ));
    }
}
