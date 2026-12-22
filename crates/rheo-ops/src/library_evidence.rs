//! Multi-book evidence composition for library how-to questions.
//!
//! A question is split into declared aspects (a procedure, a concept, an
//! implementation in a named language). Each aspect cites the same ledger's
//! passages under a declared document scope; a missing aspect is named and
//! never filled by synthesis.

use crate::library::{LibraryPassage, PassageScope, passages_for_scoped, query_terms};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// A declared kind of evidence the question asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AspectKind {
    Concept,
    Procedure,
    Implementation,
}

impl AspectKind {
    pub fn id(self) -> &'static str {
        match self {
            Self::Concept => "concept",
            Self::Procedure => "procedure",
            Self::Implementation => "implementation",
        }
    }
}

/// One evidence aspect: its content terms, optional language, and the
/// title-term scope that separates concept from implementation books.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EvidenceAspect {
    pub kind: AspectKind,
    pub terms: Vec<String>,
    pub language: Option<String>,
    pub title_terms: Vec<String>,
}

impl EvidenceAspect {
    pub fn label(&self) -> String {
        match self.kind {
            AspectKind::Concept => format!("concept ({})", self.terms.join(", ")),
            AspectKind::Procedure => format!("procedure ({})", self.terms.join(", ")),
            AspectKind::Implementation => match &self.language {
                Some(language) => format!("implementation ({language})"),
                None => "implementation".to_string(),
            },
        }
    }

    pub fn missing_reason(&self) -> String {
        match self.kind {
            AspectKind::Implementation => format!(
                "no attested {} procedure for `{}`",
                self.language.as_deref().unwrap_or("language"),
                self.terms.join(", ")
            ),
            AspectKind::Concept => {
                format!("no cited concept passage for `{}`", self.terms.join(", "))
            }
            AspectKind::Procedure => {
                format!("no cited procedure passage for `{}`", self.terms.join(", "))
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ComposedStep {
    pub page: usize,
    pub sentence: String,
    pub marker: Option<String>,
}

/// A source-attested procedure composed from one candidate library document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ComposedProcedure {
    pub document: String,
    pub topic: String,
    pub steps: Vec<ComposedStep>,
    pub complete: bool,
    pub gaps: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AspectEvidence {
    pub aspect: EvidenceAspect,
    pub passages: Vec<LibraryPassage>,
    pub missing: Option<String>,
    pub composition: Option<ComposedProcedure>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct EvidenceReport {
    pub aspects: Vec<AspectEvidence>,
}

impl EvidenceReport {
    pub fn passages(&self) -> impl Iterator<Item = (&EvidenceAspect, &LibraryPassage)> {
        self.aspects.iter().flat_map(|evidence| {
            evidence
                .passages
                .iter()
                .map(move |passage| (&evidence.aspect, passage))
        })
    }

    pub fn documents(&self) -> BTreeSet<&str> {
        self.passages()
            .map(|(_, passage)| passage.document.as_str())
            .collect()
    }

    pub fn cited_count(&self) -> usize {
        self.passages().count()
    }

    pub fn composed_count(&self) -> usize {
        self.aspects
            .iter()
            .filter(|evidence| evidence.composition.is_some())
            .count()
    }
}

/// Language/runtime nouns and their library spelling forms. This is a table,
/// not a parser branch: a language adds one row.
const LANGUAGE_ALIASES: &[(&str, &[&str])] = &[
    ("Rust", &["rust", "rs"]),
    ("TypeScript", &["typescript", "javascript", "ts", "js"]),
    ("Python", &["python", "py"]),
    ("WGSL", &["wgsl"]),
    ("Go", &["go", "golang"]),
    ("C", &["c"]),
    ("C++", &["c++", "cpp"]),
    ("C#", &["c#", "csharp"]),
    ("Java", &["java"]),
    ("Ruby", &["ruby"]),
    ("PHP", &["php"]),
    ("Swift", &["swift"]),
    ("Kotlin", &["kotlin"]),
    ("Scala", &["scala"]),
    ("Bash", &["bash"]),
    ("SQL", &["sql"]),
];

const PREPOSITIONS: &[&str] = &["in", "with", "using", "for", "from"];
const CODE_NOUNS: &[&str] = &[
    "code",
    "function",
    "program",
    "script",
    "implementation",
    "example",
    "library",
    "crate",
    "project",
    "app",
    "application",
    "module",
    "programming",
];

fn language_for_token(token: &str) -> Option<&'static str> {
    LANGUAGE_ALIASES
        .iter()
        .find(|(_, aliases)| aliases.contains(&token))
        .map(|(name, _)| *name)
}

fn language_forms(canonical: &str) -> Vec<String> {
    LANGUAGE_ALIASES
        .iter()
        .find(|(name, _)| *name == canonical)
        .map(|(_, aliases)| aliases.iter().map(|alias| (*alias).to_string()).collect())
        .unwrap_or_else(|| vec![canonical.to_ascii_lowercase()])
}

fn word_tokens(lower: &str) -> Vec<String> {
    lower
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '+' || ch == '#'))
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect()
}

/// Language/runtime nouns mentioned in a language position (`in Rust`,
/// `with Python and Go`, `Rust function`) in question order.
fn detect_languages(question: &str) -> Vec<String> {
    let lower = question.trim().to_ascii_lowercase();
    let tokens = word_tokens(&lower);
    let mut found: Vec<String> = Vec::new();
    let mut push = |name: &str| {
        if !found.iter().any(|known| known == name) {
            found.push(name.to_string());
        }
    };
    for index in 0..tokens.len() {
        if PREPOSITIONS.contains(&tokens[index].as_str()) {
            let mut cursor = index + 1;
            while cursor < tokens.len() {
                if let Some(name) = language_for_token(&tokens[cursor]) {
                    push(name);
                    cursor += 1;
                    if cursor < tokens.len()
                        && matches!(tokens[cursor].as_str(), "and" | "or" | ",")
                    {
                        cursor += 1;
                        continue;
                    }
                    break;
                }
                break;
            }
        }
        if index + 1 < tokens.len()
            && let Some(name) = language_for_token(&tokens[index])
            && CODE_NOUNS.contains(&tokens[index + 1].as_str())
        {
            push(name);
        }
    }
    found
}

/// Declare the aspects a library how-to question asks for.
pub(crate) fn plan_aspects(question: &str) -> Vec<EvidenceAspect> {
    let terms = query_terms(question);
    let languages = detect_languages(question);
    if languages.is_empty() {
        if terms.len() < 2 {
            return Vec::new();
        }
        return vec![EvidenceAspect {
            kind: AspectKind::Procedure,
            terms,
            language: None,
            title_terms: Vec::new(),
        }];
    }
    let language_tokens: BTreeSet<String> = languages
        .iter()
        .flat_map(|language| language_forms(language))
        .collect();
    let concept_terms: Vec<String> = terms
        .into_iter()
        .filter(|term| !language_tokens.contains(term))
        .collect();
    let all_title_terms: Vec<String> = languages
        .iter()
        .flat_map(|language| language_forms(language))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut aspects = Vec::new();
    if concept_terms.len() >= 2 {
        aspects.push(EvidenceAspect {
            kind: AspectKind::Concept,
            terms: concept_terms.clone(),
            language: None,
            title_terms: all_title_terms,
        });
    }
    for language in languages {
        let title_terms = language_forms(&language);
        let mut implementation_terms = concept_terms.clone();
        if implementation_terms.len() < 2 {
            let language_term = language.to_ascii_lowercase();
            if !implementation_terms.contains(&language_term) {
                implementation_terms.push(language_term);
            }
        }
        if implementation_terms.len() < 2 {
            continue;
        }
        aspects.push(EvidenceAspect {
            kind: AspectKind::Implementation,
            terms: implementation_terms,
            language: Some(language),
            title_terms,
        });
    }
    aspects
}

/// Cheap prefilter before building the reader index: only documents with at
/// least two explicit step markers can yield a composed procedure.
fn has_step_list(text: &str) -> bool {
    let mut markers = 0usize;
    for line in text.lines().map(str::trim_start) {
        let token = line.split_whitespace().next().unwrap_or("");
        let numeric = token.trim_end_matches(['.', ')']);
        let marker = numeric.chars().all(|ch| ch.is_ascii_digit()) && !numeric.is_empty()
            || (token.starts_with('(')
                && token.ends_with(')')
                && token[1..token.len() - 1]
                    .chars()
                    .all(|ch| ch.is_ascii_digit()))
            || matches!(
                token.trim_end_matches(',').to_ascii_lowercase().as_str(),
                "first" | "then" | "next" | "finally"
            );
        if marker {
            markers += 1;
            if markers >= 2 {
                return true;
            }
        }
    }
    false
}

fn scope_for(aspect: &EvidenceAspect) -> PassageScope<'_> {
    match aspect.kind {
        AspectKind::Procedure => PassageScope::All,
        AspectKind::Concept if aspect.title_terms.is_empty() => PassageScope::All,
        AspectKind::Concept => PassageScope::WithoutTitleTerms(&aspect.title_terms),
        AspectKind::Implementation => PassageScope::TitleTerms(&aspect.title_terms),
    }
}

/// Collect one cited passage set per declared aspect. Returns `(checked,
/// report)`; `checked` is false only when no library exists.
pub(crate) fn collect(
    question: &str,
    limit: usize,
    cache: &mut BTreeMap<PathBuf, String>,
) -> (bool, EvidenceReport) {
    let planned = plan_aspects(question);
    if planned.is_empty() || limit == 0 {
        return (true, EvidenceReport::default());
    }
    let mut aspects = Vec::new();
    let mut checked = false;
    let mut wordnet: Option<Option<rheo_read::wordnet::WordNet>> = None;
    for aspect in planned {
        let claim = aspect.terms.join(" ");
        let (was_checked, passages) =
            passages_for_scoped(&claim, None, limit, cache, scope_for(&aspect));
        checked |= was_checked;
        let missing = if passages.is_empty() {
            Some(aspect.missing_reason())
        } else {
            None
        };
        let composition = if passages.is_empty() {
            None
        } else {
            if wordnet.is_none() {
                wordnet = Some(crate::ask::find_lexicons().and_then(|(dir, _)| {
                    rheo_read::wordnet::WordNet::load_ask(
                        &dir,
                        Some(&rheo_read::wordnet::shared_cache_dir()),
                    )
                    .ok()
                }));
            }
            let question = format!("how to {}", aspect.terms.join(" "));
            let mut found = None;
            if let Some(Some(wordnet)) = wordnet.as_ref() {
                for passage in &passages {
                    let text = cache.entry(passage.path.clone()).or_insert_with(|| {
                        std::fs::read_to_string(&passage.path).unwrap_or_default()
                    });
                    if !has_step_list(text) {
                        continue;
                    }
                    if let Some(procedure) =
                        rheo_read::query::composition::compose_procedure(text, &question, wordnet)
                    {
                        found = Some(ComposedProcedure {
                            document: passage.document.clone(),
                            topic: procedure.topic,
                            steps: procedure
                                .steps
                                .into_iter()
                                .map(|step| ComposedStep {
                                    page: step.page,
                                    sentence: step.sentence,
                                    marker: step.marker,
                                })
                                .collect(),
                            complete: procedure.complete,
                            gaps: procedure.gaps,
                        });
                        break;
                    }
                }
            }
            found
        };
        aspects.push(AspectEvidence {
            aspect,
            passages,
            missing,
            composition,
        });
    }
    // A missing concept aspect is only worth naming when another aspect
    // carries evidence; otherwise the missing implementation/procedure is the
    // answer's boundary, not a separate concept gap.
    if aspects.iter().any(|evidence| !evidence.passages.is_empty()) {
        aspects.retain(|evidence| {
            evidence.aspect.kind != AspectKind::Concept || !evidence.passages.is_empty()
        });
    }
    (checked, EvidenceReport { aspects })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_how_to_splits_into_concept_and_implementation_aspects() {
        let aspects = plan_aspects("how to make a Clifford rotational transform in rust?");
        assert_eq!(aspects.len(), 2);
        assert_eq!(aspects[0].kind, AspectKind::Concept);
        assert_eq!(
            aspects[0].terms,
            vec!["clifford", "rotational", "transform"]
        );
        assert_eq!(aspects[0].title_terms, vec!["rs", "rust"]);
        assert_eq!(aspects[1].kind, AspectKind::Implementation);
        assert_eq!(aspects[1].language.as_deref(), Some("Rust"));
        assert_eq!(
            aspects[1].terms,
            vec!["clifford", "rotational", "transform"]
        );
    }

    #[test]
    fn a_language_free_how_to_is_one_procedure_aspect() {
        let aspects = plan_aspects("how do I bake bread in an oven?");
        assert_eq!(aspects.len(), 1);
        assert_eq!(aspects[0].kind, AspectKind::Procedure);
        assert_eq!(aspects[0].terms, vec!["bake", "bread", "oven"]);
        assert_eq!(
            aspects[0].missing_reason(),
            "no cited procedure passage for `bake, bread, oven`"
        );
    }

    #[test]
    fn several_languages_in_the_question_each_declare_an_implementation() {
        let aspects = plan_aspects("how do I parse JSON in Rust and Python?");
        let implementations: Vec<&str> = aspects
            .iter()
            .filter(|aspect| aspect.kind == AspectKind::Implementation)
            .filter_map(|aspect| aspect.language.as_deref())
            .collect();
        assert_eq!(implementations, vec!["Rust", "Python"]);
    }
}
