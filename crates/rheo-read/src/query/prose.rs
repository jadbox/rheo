//! A document as claims: the same `Spec`/`Effect` representation the code
//! path projects, each claim carrying a line span.
//!
//! The reader is line-aware. A sentence with no claim is a `Skip` with a
//! reason, never silent. Structural Markdown (headings, tables, fences) is
//! named, not read as prose.

use rheo_reason::spec::is_noun_phrase;
use rheo_reason::spec::{Span, Spec, project_claim};

/// One document sentence that yielded no claim, with the reason it refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skip {
    pub span: Span,
    pub reason: String,
    /// The sentence or line the reader refused; a coverage cause needs the
    /// text, not only a line number.
    pub sentence: String,
}

/// The claims a document projects, and the sentences it refused.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Document {
    pub specs: Vec<Spec>,
    pub skipped: Vec<Skip>,
    /// Line ranges of the paragraphs. A derivation is local to one argument:
    /// a premise from another paragraph is another argument or worked example.
    pub blocks: Vec<(usize, usize)>,
}

impl Document {
    /// Whether both spans fall in the same paragraph.
    pub fn same_block(&self, a: &Span, b: &Span) -> bool {
        self.blocks.iter().any(|(start, end)| {
            (*start..=*end).contains(&a.line) && (*start..=*end).contains(&b.line)
        })
    }
}

/// Read `text` as claim effects. `is_verb` is the caller's declared verb
/// lexicon; the engine supplies none.
pub fn read_document(label: &str, text: &str, is_verb: &dyn Fn(&str) -> bool) -> Document {
    read_document_of(label, text, "", is_verb)
}

/// Read a document whose sentences may omit their subject because an enclosing
/// declaration supplies it: a docstring's `Returns a tuple.` is about the
/// function that carries it. A sentence with its own subject is unchanged.
pub fn read_document_of(
    label: &str,
    text: &str,
    owner: &str,
    is_verb: &dyn Fn(&str) -> bool,
) -> Document {
    let mut document = Document::default();
    let mut paragraph = Paragraph::default();
    let mut fenced = false;
    let mut in_quote = false;
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let trimmed = raw.trim();
        let fence = trimmed.starts_with("```") || trimmed.starts_with("~~~");
        if fenced || fence {
            flush(&mut document, label, &mut paragraph, owner, is_verb);
            document.skipped.push(Skip {
                span: span(label, line),
                reason: "code fence".to_string(),
                sentence: trimmed.to_string(),
            });
            if fence {
                fenced = !fenced;
            }
            continue;
        }
        if trimmed.is_empty() {
            flush(&mut document, label, &mut paragraph, owner, is_verb);
            continue;
        }
        if trimmed.starts_with('#') {
            flush(&mut document, label, &mut paragraph, owner, is_verb);
            document.skipped.push(Skip {
                span: span(label, line),
                reason: "heading".to_string(),
                sentence: trimmed.to_string(),
            });
            continue;
        }
        if trimmed.starts_with('|')
            || trimmed.contains('\t')
            || crate::ops::has_table_layout(trimmed)
        {
            flush(&mut document, label, &mut paragraph, owner, is_verb);
            document.skipped.push(Skip {
                span: span(label, line),
                reason: "table row".to_string(),
                sentence: trimmed.to_string(),
            });
            continue;
        }
        if horizontal_rule(trimmed) {
            flush(&mut document, label, &mut paragraph, owner, is_verb);
            document.skipped.push(Skip {
                span: span(label, line),
                reason: "horizontal rule".to_string(),
                sentence: trimmed.to_string(),
            });
            continue;
        }
        // A blockquote is one continuous paragraph even when every source
        // line repeats `> `. Flushing each line cuts a wrapped sentence into
        // fragments; a list item, in contrast, is its own paragraph.
        if let Some(body) = trimmed.strip_prefix("> ") {
            if !in_quote {
                flush(&mut document, label, &mut paragraph, owner, is_verb);
                in_quote = true;
            }
            paragraph.push(line, body);
            continue;
        }
        if in_quote {
            flush(&mut document, label, &mut paragraph, owner, is_verb);
            in_quote = false;
        }
        if let Some(body) = marker(trimmed) {
            flush(&mut document, label, &mut paragraph, owner, is_verb);
            paragraph.push(line, body);
            continue;
        }
        paragraph.push(line, trimmed);
    }
    flush(&mut document, label, &mut paragraph, owner, is_verb);
    document
}

fn span(label: &str, line: usize) -> Span {
    Span {
        source: label.to_string(),
        line,
    }
}

fn horizontal_rule(line: &str) -> bool {
    let marks: Vec<char> = line.chars().filter(|ch| !ch.is_whitespace()).collect();
    marks.len() >= 3
        && matches!(marks[0], '-' | '*' | '_')
        && marks.iter().all(|ch| *ch == marks[0])
}

/// The body of a list item or blockquote, if the line opens one.
fn marker(line: &str) -> Option<&str> {
    if let Some(body) = ["- ", "* ", "+ "]
        .iter()
        .find_map(|cue| line.strip_prefix(cue))
    {
        return Some(body);
    }
    let digits = line.chars().take_while(|ch| ch.is_ascii_digit()).count();
    if digits > 0
        && let Some(body) = line[digits..]
            .strip_prefix(". ")
            .or_else(|| line[digits..].strip_prefix(") "))
    {
        return Some(body);
    }
    None
}

/// A wrapped paragraph, with the line each byte offset came from.
#[derive(Default)]
struct Paragraph {
    text: String,
    origins: Vec<(usize, usize)>,
}

impl Paragraph {
    fn push(&mut self, line: usize, fragment: &str) {
        let fragment = fragment.trim();
        if fragment.is_empty() {
            return;
        }
        if !self.text.is_empty() {
            self.text.push(' ');
        }
        self.origins.push((self.text.len(), line));
        self.text.push_str(fragment);
    }

    fn line_at(&self, offset: usize) -> usize {
        self.origins
            .iter()
            .rev()
            .find(|(at, _)| *at <= offset)
            .map(|(_, line)| *line)
            .unwrap_or(1)
    }
}

fn flush(
    document: &mut Document,
    label: &str,
    paragraph: &mut Paragraph,
    owner: &str,
    is_verb: &dyn Fn(&str) -> bool,
) {
    let text = std::mem::take(&mut *paragraph);
    if let (Some((_, first)), Some((_, last))) = (text.origins.first(), text.origins.last()) {
        document.blocks.push((*first, *last));
    }
    for (start, end) in sentence_ranges(&text.text) {
        let Some(raw) = text.text.get(start..end) else {
            continue;
        };
        let lead = raw.len() - raw.trim_start().len();
        let sentence = raw.trim();
        if sentence.is_empty() {
            continue;
        }
        let at = start + lead;
        let line = text.line_at(at);
        let span = span(label, line);
        if !sentence.ends_with('.') {
            let reason = if sentence.ends_with(['?', '!']) {
                "not a declarative claim"
            } else {
                "no terminal period"
            };
            document.skipped.push(Skip {
                span: span.clone(),
                reason: reason.to_string(),
                sentence: sentence.to_string(),
            });
            continue;
        }
        if is_noun_phrase(sentence, is_verb) {
            document.skipped.push(Skip {
                span: span.clone(),
                reason: "noun phrase, not a clause".to_string(),
                sentence: sentence.to_string(),
            });
            continue;
        }
        // A claim is a clause; the sentence is its provenance parent. Split
        // the sentence at its clause boundaries and project each clause, so a
        // multi-clause sentence does not read as one long predicate.
        for clause in crate::patterns::split_clauses_with(sentence, is_verb) {
            let clause = clause.trim().trim_end_matches('.').trim();
            if clause.is_empty() {
                continue;
            }
            let clause_at = text
                .text
                .get(at..)
                .and_then(|rest| rest.find(clause))
                .map(|offset| at + offset)
                .unwrap_or(at);
            let projected = format!("{clause}.");
            let (claim, own_subject) = match project_claim(label, &projected, line, is_verb) {
                Some(spec) => (Some(spec), true),
                None => (
                    project_claim_subject_less(label, &projected, line, owner, is_verb),
                    false,
                ),
            };
            match claim {
                Some(mut spec) => {
                    // The citation is the seam: the line holding the subject's
                    // last word, the relation, and the object's head. A wrap
                    // before the seam is layout; a seam split across lines has no
                    // single citation and refuses by name.
                    let Some(claim_effect) = rheo_reason::spec::claim_effect(&spec) else {
                        document.skipped.push(Skip {
                            span: span.clone(),
                            reason: "an effect with no claim".to_string(),
                            sentence: projected.clone(),
                        });
                        continue;
                    };
                    // A clause whose subject or object is punctuation only is
                    // an OCR/split artifact, not a claim. Refuse it by name so
                    // every projected claim is a signed atom.
                    let has_word = |text: &str| text.chars().any(|ch| ch.is_alphanumeric());
                    if !has_word(&claim_effect.subject) || !has_word(&claim_effect.object) {
                        document.skipped.push(Skip {
                            span: span.clone(),
                            reason: "a clause with no subject or object".to_string(),
                            sentence: projected.clone(),
                        });
                        continue;
                    }
                    let Some((seam, split)) =
                        seam_line(&text, clause_at, &projected, claim_effect, own_subject)
                    else {
                        document.skipped.push(Skip {
                            span: span.clone(),
                            reason: "the claim's frame is not in its sentence".to_string(),
                            sentence: projected.clone(),
                        });
                        continue;
                    };
                    if let Some(effect) = spec
                        .effects
                        .iter_mut()
                        .find(|effect| effect.kind != "guard")
                    {
                        effect.span.line = seam;
                        if split {
                            // The citation is the value's line; the subject tail
                            // and relation are above it.
                            effect.form = "split".to_string();
                        }
                    }
                    document.specs.push(spec);
                }
                None => document.skipped.push(Skip {
                    span: span.clone(),
                    reason: rheo_reason::spec::subordinate_lead(&projected)
                        .unwrap_or("no claim in the declared verb lexicon")
                        .to_string(),
                    sentence: projected,
                }),
            }
        }
    }
}

/// The seam line: the line on which the subject's last word (when the subject
/// is in the sentence), the relation, and the object's head all occur. `None`
/// when the seam spans lines, so the citation is never guessed.
fn seam_line(
    text: &Paragraph,
    at: usize,
    sentence: &str,
    effect: &rheo_reason::spec::Effect,
    own_subject: bool,
) -> Option<(usize, bool)> {
    // The projector strips the final period and collapses runs before it
    // frames the claim; match the parsed words in order, so the source's own
    // spacing (a double space, a wrap) does not change the citation.
    let sentence = sentence.trim_end_matches('.');
    let relation = effect.relation.trim();
    let mut cursor = 0usize;
    if !own_subject {
        // A subject-less claim inherits the declaration's name; the sentence
        // starts with the verb, which the projector lowercased.
        let first = sentence.split_whitespace().next()?;
        if !first.eq_ignore_ascii_case(relation) {
            return None;
        }
        cursor = first.len();
    }
    let mut find = |needle: &str| -> Option<usize> {
        let position = sentence[cursor..].find(needle)? + cursor;
        cursor = position + needle.len();
        Some(position)
    };
    let debug = std::env::var_os("RHEO_SEAM_DEBUG").is_some();
    let mut subject_tail = None;
    if own_subject {
        for word in effect.subject.split_whitespace() {
            match find(word) {
                Some(position) => subject_tail = Some(position),
                None => {
                    if debug {
                        eprintln!("seam: subject word {word:?} not found in {sentence:?}");
                    }
                    return None;
                }
            }
        }
    }
    let relation_at = if own_subject {
        match find(relation) {
            Some(position) => position,
            None => {
                if debug {
                    eprintln!("seam: relation {relation:?} not found in {sentence:?}");
                }
                return None;
            }
        }
    } else {
        0
    };
    let object_head = effect.object.split_whitespace().next()?;
    let Some(object_at) = find(object_head) else {
        if debug {
            eprintln!("seam: object head {object_head:?} not found in {sentence:?}");
        }
        return None;
    };
    let seam = text.line_at(at + relation_at);
    let tail_on_seam = subject_tail.is_none_or(|tail| text.line_at(at + tail) == seam);
    let object_on_seam = text.line_at(at + object_at) == seam;
    if tail_on_seam && object_on_seam {
        return Some((seam, false));
    }
    // A split seam still has a checkable citation: the object head's line,
    // which holds the value. The split is labelled, so a reader knows the
    // subject tail and relation sit on the line(s) above.
    let object_line = text.line_at(at + object_at);
    if debug {
        eprintln!("seam: split, citing the object head line {object_line} in {sentence:?}");
    }
    Some((object_line, true))
}

/// The one Complex of a document's signed claims: each predicate scoped by
/// its guard, so a conditional and an unconditional claim are different
/// assertions. A spec that states no predicate claim adds nothing.
pub fn claim_pack(document: &Document) -> rheo_reason::project_complex::ComplexProgram {
    let mut program = rheo_reason::project_complex::ComplexProgram::new();
    for spec in &document.specs {
        program.add_signed_spec(spec);
    }
    program
}

/// One claim declared by the user in the session. It is not a document claim:
/// its citation is the conversation turn, and it enters the pack as the
/// `declared` tier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredInput {
    pub subject: String,
    pub predicate: String,
    pub polarity: String,
    pub modality: String,
    pub condition: Option<String>,
    pub turn: usize,
}

/// The document’s signed claims plus the session’s declared claims, in one
/// `ComplexProgram`. A contradiction between the two tiers is proved by the
/// pack’s `declared-contradiction` rules; the observed claim keeps its
/// `source:line:order` citation and the declared claim keeps its turn.
pub fn claim_pack_with_declared(
    document: &Document,
    declared: &[DeclaredInput],
) -> rheo_reason::project_complex::ComplexProgram {
    let mut program = claim_pack(document);
    add_declared_inputs(&mut program, declared);
    program
}

/// One scope entry in the manifest: the content key, the citation label, and
/// the document text. The same content may appear in the library and the
/// session; the key is the deduplication identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeEntry {
    pub key: String,
    pub label: String,
    pub text: String,
}

/// One `ComplexProgram` over a library/session manifest. Entries with the same
/// content key enter once; the first entry is the retained citation. A
/// declared claim is added once, after the observed claims.
pub fn claim_pack_scope(
    entries: &[ScopeEntry],
    is_verb: &dyn Fn(&str) -> bool,
    declared: &[DeclaredInput],
) -> rheo_reason::project_complex::ComplexProgram {
    let mut program = rheo_reason::project_complex::ComplexProgram::new();
    let mut seen = std::collections::BTreeSet::new();
    for entry in entries {
        if !seen.insert(entry.key.clone()) {
            continue;
        }
        let document = read_document(&entry.label, &entry.text, is_verb);
        for spec in &document.specs {
            program.add_signed_spec(spec);
        }
    }
    add_declared_inputs(&mut program, declared);
    program
}

fn add_declared_inputs(
    program: &mut rheo_reason::project_complex::ComplexProgram,
    declared: &[DeclaredInput],
) {
    for (index, input) in declared.iter().enumerate() {
        let condition = input
            .condition
            .as_deref()
            .unwrap_or(rheo_reason::project_complex::ComplexProgram::UNCONDITIONAL);
        let claim = format!("session:{}:{}", input.turn, index);
        program.add_declared_claim(
            &claim,
            &input.subject,
            &input.predicate,
            &input.polarity,
            &input.modality,
            condition,
            input.turn,
        );
    }
}

/// A repeated definition in a document: the defined value and the observed
/// subjects the law `def(?x, VALUE) :- member(?x)` re-derives.
#[derive(Clone, Debug)]
pub struct DocumentFactoring {
    pub value: String,
    pub subjects: Vec<String>,
    pub factorization: rheo_reason::factoring::Factorization,
}

/// A factoring candidate is a short noun phrase: no relative pronoun, no
/// coordinator, no internal verb, no code/fence token. A fragment is refused,
/// never merged.
fn clean_subject(text: &str, is_verb: &dyn Fn(&str) -> bool) -> bool {
    clean_noun_phrase(text, 5, is_verb)
        && !starts_with_preposition(text)
        && !text.contains(['\u{60}', '*'])
}

/// The defined value is a short noun or adjective phrase, not a prepositional,
/// pronominal, or relative fragment.
fn clean_value(text: &str, is_verb: &dyn Fn(&str) -> bool) -> bool {
    clean_noun_phrase(text, 3, is_verb)
        && !starts_with_preposition(text)
        && !text.contains(['\u{60}', '*'])
        && !is_pronoun(text)
}

fn clean_noun_phrase(text: &str, max: usize, is_verb: &dyn Fn(&str) -> bool) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() || words.len() > max || text.contains([',', ';']) {
        return false;
    }
    words.iter().all(|word| {
        let bare = word.trim_matches(|ch: char| !ch.is_alphanumeric() && ch != '_');
        let lower = bare.to_ascii_lowercase();
        !matches!(
            lower.as_str(),
            "that"
                | "which"
                | "who"
                | "whom"
                | "whose"
                | "where"
                | "when"
                | "and"
                | "or"
                | "but"
                | "because"
                | "although"
                | "while"
                | "if"
                | "unless"
        ) && !is_verb(&lower)
    })
}

fn is_pronoun(text: &str) -> bool {
    matches!(
        text.split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "it" | "this" | "that" | "they" | "these" | "those" | "he" | "she" | "we" | "i" | "you"
    )
}

fn starts_with_preposition(text: &str) -> bool {
    matches!(
        text.split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "in" | "on"
            | "without"
            | "only"
            | "not"
            | "at"
            | "for"
            | "with"
            | "by"
            | "from"
            | "to"
            | "of"
            | "as"
            | "into"
            | "over"
            | "under"
            | "than"
    )
}

/// Factor the document's positive predicate claims into one law per defined
/// value plus the observed subject table. The observed set is not a declared
/// class: the law ranges only over the subjects the text attests.
pub fn factor_document(
    document: &Document,
    is_verb: &dyn Fn(&str) -> bool,
) -> Vec<DocumentFactoring> {
    use rheo_reason::project_complex::signed_claim;
    use std::collections::{BTreeMap, BTreeSet};

    let mut values: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for spec in &document.specs {
        let Some(claim) = signed_claim(spec) else {
            continue;
        };
        if claim.polarity != "positive" {
            continue;
        }
        values
            .entry(claim.predicate.clone())
            .or_default()
            .push((claim.subject.clone(), claim.claim.clone()));
    }
    let mut out = Vec::new();
    for (value, subjects) in values {
        // Precision gate: a clean definition is a short noun-phrase subject
        // and a short noun/adjective value. A fragment refuses the group.
        if !clean_value(&value, is_verb)
            || subjects
                .iter()
                .any(|(subject, _)| !clean_subject(subject, is_verb))
        {
            continue;
        }
        let unique: BTreeSet<&String> = subjects.iter().map(|(subject, _)| subject).collect();
        if unique.len() < 2 {
            continue;
        }
        let member = format!("of_{:x}", rheo_reason::fnv1a64(value.as_bytes()));
        let mut source = String::from("sort entity.\npred def(entity, entity).\n");
        source.push_str(&format!("pred {member}(entity).\n"));
        let mut seen = BTreeSet::new();
        for (subject, claim) in &subjects {
            if !seen.insert(subject.clone()) {
                continue;
            }
            source.push_str(&format!("fact @src({claim:?}) {member}({subject:?}).\n"));
            source.push_str(&format!(
                "fact @src({claim:?}) def({subject:?}, {value:?}).\n"
            ));
        }
        let Ok(program) = rheo_reason::parse_program(&source) else {
            continue;
        };
        let Ok(knowledge) = rheo_reason::evaluate(&program) else {
            continue;
        };
        let Ok(factorization) = rheo_reason::factor(&knowledge, "def", &value, &member) else {
            continue;
        };
        out.push(DocumentFactoring {
            value,
            subjects: subjects
                .iter()
                .map(|(subject, _)| subject.clone())
                .collect(),
            factorization,
        });
    }
    out.sort_by(|a, b| {
        b.subjects
            .len()
            .cmp(&a.subjects.len())
            .then(a.value.cmp(&b.value))
    });
    out
}

/// A subject-less sentence inherits the enclosing declaration's name: a
/// docstring's `Returns a tuple.` is `\`parse\` returns a tuple.`. Only the
/// first word can be the verb, so a sentence with a subject is untouched.
fn project_claim_subject_less(
    label: &str,
    sentence: &str,
    line: usize,
    owner: &str,
    is_verb: &dyn Fn(&str) -> bool,
) -> Option<Spec> {
    if owner.is_empty() {
        return None;
    }
    let body = sentence.strip_suffix('.')?;
    let (first, rest) = body.split_once(' ')?;
    let verb = first.to_lowercase();
    if !is_verb(&verb) {
        return None;
    }
    project_claim(label, &format!("`{owner}` {verb} {rest}."), line, is_verb)
}

/// Compare a document claim with a function declaration. The claim names the
/// function in a backticked token (in its subject or object); its own render is
/// the prose side, so the verdict is between what the document said and what
/// the code declares. `None` when the claim names no function at all.
/// Returns the value when `!(doc.ret == ReturnKind::Unknown) && !(body_kind == ReturnKind::Unknown) && !(agree)`, or `None` otherwise.
pub fn compare_claim(spec: &Spec, source: &str) -> Option<rheo_reason::signature::Verdict> {
    let (partial, doc_span) = claim_partial(spec)?;
    Some(rheo_reason::signature::compare_partial(
        &partial, source, &doc_span,
    ))
}

/// The fields a claim states and its doc span, without a source to compare. A
/// caller with its own signature reader (a language adapter) supplies both.
pub fn claim_partial(spec: &Spec) -> Option<(rheo_reason::signature::PartialSignature, String)> {
    let effect = spec.effects.first()?;
    let name = claim_name(effect)?;
    let sentence = rheo_reason::spec::render_prose(spec).ok()?;
    let doc = rheo_reason::signature::from_doc(&sentence).ok()?;
    // A claim states only what it states: `returns a string` does not claim an
    // arity, so the comparison is the fields the prose carries.
    let partial = rheo_reason::signature::PartialSignature {
        name: name.to_string(),
        arity: None,
        ret: (doc.ret != rheo_reason::signature::ReturnKind::Unknown).then_some(doc.ret),
    };
    Some((
        partial,
        format!("{}:{}", effect.span.source, effect.span.line),
    ))
}

/// Compare a document claim's stated return kind with the value the body
/// constructs. The declaration names the wrapper; the prose names the payload,
/// so `Some(1)` is a number, not only an option. A body the scan cannot
/// classify is a refusal, not a guess.
/// Returns the value when `spec.effects.first().is_some() && claim_name(effect).is_some() && rheo_reason::spec::render_prose(spec).ok().is_some() && from_doc(&sentence).ok().is_some() && !(doc.ret == ReturnKind::Unknown) && !(body_kind == ReturnKind::Unknown) && !(agree)`, or `None` otherwise.
pub fn compare_claim_body(spec: &Spec, body: &str) -> Option<rheo_reason::signature::Verdict> {
    use rheo_reason::signature::{
        ReturnKind, Verdict, from_doc, kind_from_body, payload_from_body,
    };
    let effect = spec.effects.first()?;
    let _name = claim_name(effect)?;
    let sentence = rheo_reason::spec::render_prose(spec).ok()?;
    let doc = from_doc(&sentence).ok()?;
    if doc.ret == ReturnKind::Unknown {
        return None;
    }
    let body_kind = kind_from_body(body);
    if body_kind == ReturnKind::Unknown {
        return Some(Verdict::Refusal(
            "the body kind is not in the kind table".to_string(),
        ));
    }
    let payload = payload_from_body(body);
    let span = format!("{}:{}", effect.span.source, effect.span.line);
    let agree = if matches!(doc.ret, ReturnKind::Option | ReturnKind::Result) {
        doc.ret == body_kind
    } else {
        doc.ret == payload
    };
    if agree {
        Some(Verdict::Match)
    } else {
        Some(Verdict::Mismatch {
            field: "return",
            doc: doc.ret.label().to_string(),
            source: payload.label().to_string(),
            doc_span: span,
            source_span: "body".to_string(),
        })
    }
}

/// The function a claim names, if the token is an identifier.
pub fn claim_function(spec: &Spec) -> Option<&str> {
    claim_name(spec.effects.first()?)
}

/// The function a claim names, if the token is an identifier.
fn claim_name(effect: &rheo_reason::spec::Effect) -> Option<&str> {
    let name = backticked(&effect.subject).or_else(|| backticked(&effect.object))?;
    (!name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.'))
    .then_some(name)
}

/// The first backticked token of a phrase.
fn backticked(text: &str) -> Option<&str> {
    let mut parts = text.split('`');
    parts.next();
    parts.next()
}

/// Byte ranges of the sentences in one paragraph. A period splits only before
/// a capital or an opening mark, so a path, a decimal, or an abbreviation does
/// not invent a sentence.
fn sentence_ranges(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut ranges = Vec::new();
    let mut start = 0usize;
    let mut at = 0usize;
    while at < bytes.len() {
        let terminal = matches!(bytes[at], b'.' | b'?' | b'!');
        if !terminal {
            at += 1;
            continue;
        }
        let mut next = at + 1;
        if next < bytes.len() && !bytes[next].is_ascii_whitespace() {
            at += 1;
            continue;
        }
        while next < bytes.len() && bytes[next].is_ascii_whitespace() {
            next += 1;
        }
        // A conclusion marker opens its own clause: `... S. ∴ S.` is two
        // sentences, and the marker is discourse, not the second subject.
        let opens = next >= bytes.len()
            || bytes[next].is_ascii_uppercase()
            || bytes[next..].starts_with("∴".as_bytes())
            || matches!(bytes[next], b'`' | b'"' | b'\'' | b'[' | b'*' | b'_' | b'(');
        if opens {
            ranges.push((start, at + 1));
            start = at + 1;
        }
        at += 1;
    }
    if start < bytes.len() {
        ranges.push((start, bytes.len()));
    }
    ranges
}

#[cfg(test)]
mod glossary_tests {
    use super::read_document;

    #[test]
    fn a_glossary_table_row_is_a_skip_not_a_claim() {
        let document = read_document(
            "glossary",
            "implicate order\tan unbroken wholeness\n",
            &|_| true,
        );
        assert!(document.specs.is_empty(), "{:?}", document.specs);
        assert!(
            document
                .skipped
                .iter()
                .any(|skip| skip.reason == "table row"
                    && skip.sentence.contains("implicate order")),
            "{:?}",
            document.skipped
        );
    }
}
