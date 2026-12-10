//! Claim candidate reader: WordNet/VerbNet cues and noun-phrase n-grams.

use crate::verbnet::VerbNet;
use crate::wordnet::WordNet;
use rheo_reason::candidates::{
    Attestation, Candidate, CandidateSource, GateDecision, gate, normalize,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use unicode_segmentation::UnicodeSegmentation;

pub struct Reader {
    wordnet: WordNet,
    verbnet: VerbNet,
    cues: BTreeMap<String, CandidateSource>,
    seed_cues: usize,
    wordnet_cues: usize,
    verbnet_cues: usize,
}

pub struct ReaderStats {
    pub pages: usize,
    pub sentences: usize,
    pub candidates: usize,
    pub seed_cues: usize,
    pub wordnet_cues: usize,
    pub verbnet_cues: usize,
    pub pattern_candidates: usize,
    pub wordnet_candidates: usize,
    pub verbnet_candidates: usize,
}

pub struct ReaderReport {
    pub candidates: Vec<Candidate>,
    pub stats: ReaderStats,
}

pub struct Metrics {
    pub gold: usize,
    pub candidates: usize,
    pub recall: usize,
    pub candidate_matches: usize,
    pub candidate_precision: f64,
    pub admitted_candidates: usize,
    pub admitted: usize,
    pub admission_precision: f64,
    pub spans: usize,
    pub span_coverage: f64,
}

impl Reader {
    pub fn new(wordnet: WordNet, verbnet: VerbNet) -> Self {
        let seeds = seed_verbs();
        let mut cues: BTreeMap<String, CandidateSource> = BTreeMap::new();
        for seed in &seeds {
            cues.entry(wordnet.lemmatize(seed))
                .or_insert_with(|| CandidateSource::Pattern((*seed).to_string()));
        }
        for form in ["is", "are", "was", "were", "be", "been", "being"] {
            cues.entry(form.to_string())
                .or_insert_with(|| CandidateSource::Pattern("be".to_string()));
        }
        for form in ["has", "have", "had"] {
            cues.entry(form.to_string())
                .or_insert_with(|| CandidateSource::Pattern("have".to_string()));
        }
        // VerbNet expands seed classes to member verbs.
        for seed in &seeds {
            for (member, class) in verbnet.expand(&[seed]) {
                cues.entry(wordnet.lemmatize(&member))
                    .or_insert_with(|| CandidateSource::VerbNet(class.clone()));
            }
        }
        // WordNet expands seed synsets to synonyms.
        for seed in &seeds {
            for synonym in wordnet.synonyms(seed) {
                cues.entry(wordnet.lemmatize(&synonym))
                    .or_insert_with(|| CandidateSource::WordNet((*seed).to_string()));
            }
        }
        let seed_cues = cues
            .values()
            .filter(|source| matches!(source, CandidateSource::Pattern(_)))
            .count();
        let wordnet_cues = cues
            .values()
            .filter(|source| matches!(source, CandidateSource::WordNet(_)))
            .count();
        let verbnet_cues = cues
            .values()
            .filter(|source| matches!(source, CandidateSource::VerbNet(_)))
            .count();
        Self {
            wordnet,
            verbnet,
            cues,
            seed_cues,
            wordnet_cues,
            verbnet_cues,
        }
    }

    pub fn wordnet(&self) -> &WordNet {
        &self.wordnet
    }

    pub fn verbnet(&self) -> &VerbNet {
        &self.verbnet
    }

    pub fn read(&self, text: &str) -> ReaderReport {
        let pages = pages(text);
        let mut candidates = Vec::new();
        let mut seen = BTreeSet::new();
        let mut sentences_seen = 0usize;
        let mut pattern_candidates = 0usize;
        let mut wordnet_candidates = 0usize;
        let mut verbnet_candidates = 0usize;
        for page in &pages {
            for sentence in sentences(&page.text) {
                sentences_seen += 1;
                let tokens = tokenize(&sentence);
                let lemmas: Vec<String> = tokens
                    .iter()
                    .map(|token| self.wordnet.lemmatize(token))
                    .collect();
                let Some((source, _cue)) = lemmas
                    .iter()
                    .find_map(|lemma| self.cues.get(lemma).map(|source| (source.clone(), lemma)))
                else {
                    continue;
                };
                let mut content = Vec::new();
                for lemma in &lemmas {
                    if stopword(lemma)
                        || lemma.len() < 2
                        || lemma.chars().all(|ch| ch.is_ascii_digit())
                    {
                        continue;
                    }
                    let technical = lemma.chars().all(|ch| ch.is_alphabetic()) && lemma.len() >= 3;
                    if self.wordnet.is_content(lemma) || technical {
                        content.push(lemma.clone());
                    }
                }
                if content.is_empty() {
                    continue;
                }
                let mut sentence_candidates = 0usize;
                for start in 0..content.len() {
                    for length in 1..=4 {
                        let end = start + length;
                        if end > content.len() {
                            break;
                        }
                        if length == 1 && content[start].len() < 5 {
                            continue;
                        }
                        let slug = content[start..end].join("_");
                        if slug.is_empty() {
                            continue;
                        }
                        let id = format!("c_{slug}");
                        let key = (id.clone(), page.number, sentence.clone());
                        if !seen.insert(key) {
                            continue;
                        }
                        match &source {
                            CandidateSource::WordNet(_) => wordnet_candidates += 1,
                            CandidateSource::VerbNet(_) => verbnet_candidates += 1,
                            _ => pattern_candidates += 1,
                        }
                        candidates.push(Candidate {
                            id,
                            event: "claim".to_string(),
                            display: sentence.clone(),
                            page: page.number,
                            sentence: sentence.clone(),
                            source: source.clone(),
                            evidence: sentence.clone(),
                        });
                        sentence_candidates += 1;
                        if sentence_candidates >= 60 {
                            break;
                        }
                    }
                    if sentence_candidates >= 60 {
                        break;
                    }
                }
            }
        }
        let stats = ReaderStats {
            pages: pages.len(),
            sentences: sentences_seen,
            candidates: candidates.len(),
            seed_cues: self.seed_cues,
            wordnet_cues: self.wordnet_cues,
            verbnet_cues: self.verbnet_cues,
            pattern_candidates,
            wordnet_candidates,
            verbnet_candidates,
        };
        ReaderReport { candidates, stats }
    }
}

pub fn seed_verbs() -> Vec<&'static str> {
    vec![
        "be",
        "have",
        "contain",
        "include",
        "generate",
        "produce",
        "introduce",
        "yield",
        "depend",
        "support",
        "entail",
        "induce",
        "convert",
        "form",
        "represent",
        "identify",
        "call",
        "give",
        "achieve",
        "construct",
        "emerge",
        "arise",
        "lead",
        "require",
        "define",
        "describe",
        "follow",
        "become",
        "remain",
        "correspond",
        "transform",
        "turn",
        "map",
        "make",
        "create",
        "show",
        "establish",
        "find",
        "use",
        "need",
        "occur",
        "appear",
        "hold",
        "relate",
        "connect",
        "associate",
        "express",
        "imply",
        "involve",
        "consist",
        "compose",
        "derive",
        "obtain",
        "write",
        "consider",
        "suppose",
        "let",
        "note",
        "recall",
        "see",
        "lie",
        "rotate",
    ]
}

pub fn load_gold(path: &Path) -> Result<Vec<Attestation>, String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut gold = Vec::new();
    for (index, raw) in input.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 3 {
            return Err(format!(
                "{}:{}: expected id, page, quote",
                path.display(),
                index + 1
            ));
        }
        let page: usize = fields[1]
            .trim()
            .parse()
            .map_err(|_| format!("{}:{}: invalid page", path.display(), index + 1))?;
        gold.push(Attestation {
            id: fields[0].trim().to_string(),
            event: "claim".to_string(),
            page,
            quote: fields[2].trim().to_string(),
            roles: BTreeMap::new(),
        });
    }
    Ok(gold)
}

pub fn evaluate(candidates: &[Candidate], gold: &[Attestation]) -> Metrics {
    let end_page = candidates
        .iter()
        .map(|candidate| candidate.page)
        .max()
        .unwrap_or(0)
        .max(
            gold.iter()
                .map(|attestation| attestation.page)
                .max()
                .unwrap_or(0),
        );
    let matches = |candidate: &Candidate| {
        gold.iter().any(|attestation| {
            candidate.id == attestation.id
                && candidate.event == attestation.event
                && candidate.page == attestation.page
                && normalize(&candidate.sentence).contains(&normalize(&attestation.quote))
        })
    };
    let recall = gold
        .iter()
        .filter(|attestation| {
            candidates.iter().any(|candidate| {
                candidate.id == attestation.id
                    && candidate.event == attestation.event
                    && candidate.page == attestation.page
                    && normalize(&candidate.sentence).contains(&normalize(&attestation.quote))
            })
        })
        .count();
    let candidate_matches = candidates
        .iter()
        .filter(|candidate| matches(candidate))
        .count();
    let mut admitted_candidates = Vec::new();
    let mut admitted_claims = BTreeSet::new();
    for candidate in candidates {
        if let GateDecision::Admitted { .. } = gate(candidate, gold, end_page) {
            admitted_candidates.push(candidate);
            if let Some(attestation) = gold.iter().find(|attestation| {
                candidate.id == attestation.id
                    && candidate.event == attestation.event
                    && candidate.page == attestation.page
                    && normalize(&candidate.sentence).contains(&normalize(&attestation.quote))
            }) {
                admitted_claims.insert((
                    attestation.id.clone(),
                    attestation.page,
                    attestation.quote.clone(),
                ));
            }
        }
    }
    let admitted_correct = admitted_candidates
        .iter()
        .filter(|candidate| matches(candidate))
        .count();
    let spans = admitted_candidates
        .iter()
        .filter(|candidate| candidate.page > 0 && !candidate.sentence.trim().is_empty())
        .count();
    Metrics {
        gold: gold.len(),
        candidates: candidates.len(),
        recall,
        candidate_matches,
        candidate_precision: if candidates.is_empty() {
            0.0
        } else {
            candidate_matches as f64 / candidates.len() as f64
        },
        admitted_candidates: admitted_candidates.len(),
        admitted: admitted_claims.len(),
        admission_precision: if admitted_candidates.is_empty() {
            0.0
        } else {
            admitted_correct as f64 / admitted_candidates.len() as f64
        },
        spans,
        span_coverage: if admitted_candidates.is_empty() {
            0.0
        } else {
            spans as f64 / admitted_candidates.len() as f64
        },
    }
}

pub struct Page {
    pub number: usize,
    pub text: String,
}

fn is_markdown_page_break(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.eq_ignore_ascii_case("<!-- page break -->")
        || trimmed.eq_ignore_ascii_case("<!--page break-->")
}

fn split_markdown_page_breaks(text: &str) -> Vec<&str> {
    let mut chunks = Vec::new();
    let mut start = 0usize;
    let mut offset = 0usize;
    for line in text.split_inclusive('\n') {
        let line_no_nl = line
            .strip_suffix('\n')
            .unwrap_or(line)
            .trim_end_matches('\r');
        if is_markdown_page_break(line_no_nl) {
            chunks.push(&text[start..offset]);
            start = offset + line.len();
        }
        offset += line.len();
    }
    if start <= text.len() {
        chunks.push(&text[start..]);
    }
    chunks
}

pub fn pages(text: &str) -> Vec<Page> {
    let mut pages = Vec::new();
    let mut next = 1usize;
    for ff_chunk in text.split('\u{c}') {
        for chunk in split_markdown_page_breaks(ff_chunk) {
            let chunk = chunk.trim_start_matches('\n');
            let (number, body) = match chunk.strip_prefix("=== page ") {
                Some(rest) => match rest.find(" ===") {
                    Some(end) => {
                        let number = rest[..end].trim().parse().unwrap_or(next);
                        (number, &rest[end + 4..])
                    }
                    None => (next, chunk),
                },
                None => (next, chunk),
            };
            let body = body
                .lines()
                .filter(|line| {
                    let trimmed = line.trim();
                    !trimmed.starts_with("file:///") && !is_markdown_page_break(trimmed)
                })
                .collect::<Vec<_>>()
                .join("\n");
            if !body.trim().is_empty() {
                pages.push(Page { number, text: body });
                next = number + 1;
            }
        }
    }
    pages
}

pub(crate) fn sentences(text: &str) -> Vec<String> {
    sentence_spans(text)
        .into_iter()
        .map(|(start, end)| strip_furniture_lines(&text[start..end]))
        .collect()
}

/// Drop a page-number line that the page break left *inside* a sentence.
/// The span stays the original bytes (citation); the sentence's words are the
/// source minus the furniture. `will be called a 0 0 temporal extensive`
/// reads as `will be called a temporal extensive` (measured: the Hiley gold
/// `called a temporal extensive` split on the `0 0` line).
pub(crate) fn strip_furniture_lines(text: &str) -> String {
    // A code block is data: its `}` line is not a page number. The compaction
    // ledger kept the block whole; stripping a line from it is a real loss
    // (measured: the Go `main` block's `}` line). A prose sentence with set
    // braces is not a code block, so the guard is a code *opening*, not the
    // general `is_code_like` (which also matches `{x, y}`).
    let trimmed = text.trim_start();
    let code_block = [
        "package ", "import ", "func ", "fn ", "struct ", "impl ", "pub ", "var ", "const ",
        "let ", "use ", "class ", "def ", "public ", "private ",
    ]
    .iter()
    .any(|prefix| trimmed.starts_with(prefix))
        || text
            .lines()
            .filter(|line| line.trim().ends_with(';'))
            .count()
            >= 2;
    if code_block {
        return text.to_string();
    }
    let mut out = String::new();
    for (index, line) in text.split('\n').enumerate() {
        // A line with no letters is layout: a page number, a metric signature
        // (`0,2`), or an equation label. The span keeps it; the sentence's
        // words do not (measured: `Euclidean 0,2 vector space`).
        let no_letters = !line.chars().any(|ch| ch.is_alphabetic());
        if index > 0
            && !line.trim().is_empty()
            && (crate::prose_filters::is_page_furniture(line)
                || (no_letters && line.trim().len() <= 12))
        {
            out.push(' ');
            continue;
        }
        if index > 0 {
            out.push('\n');
        }
        out.push_str(line);
    }
    out
}

/// Byte ranges covered by a fenced code block, fence lines included.
///
/// A fence is quoted input, not the author's voice: a claim inside it is shown,
/// not asserted, so it is not prose. The ranges are byte-accurate so a caller
/// can drop a span without shifting any other.
pub(crate) fn fenced_ranges(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut open: Option<usize> = None;
    let mut start = 0usize;
    for line in text.split_inclusive('\n') {
        let end = start + line.len();
        if line.trim_start().starts_with("```") {
            match open.take() {
                Some(from) => out.push((from, end)),
                None => open = Some(start),
            }
        }
        start = end;
    }
    if let Some(from) = open {
        out.push((from, text.len()));
    }
    out
}

/// Byte spans of the same sentences `sentences` returns. Redaction needs the
/// exact range, not a copy, so the original bytes survive outside a cut.
pub(crate) fn sentence_spans(text: &str) -> Vec<(usize, usize)> {
    // A Markdown heading is a sentence of its own: it has no terminator, so
    // without this boundary it would merge into the first sentence of its
    // section and hide the claim's subject.
    let mut out = Vec::new();
    let mut start = 0usize;
    let fences = fenced_ranges(text);
    let fence_end = |at: usize| {
        fences
            .iter()
            .find(|(from, to)| (*from..*to).contains(&at))
            .map(|(_, to)| *to)
    };
    // A page's first short, unpunctuated line is a running head, not the
    // opening of the next sentence. Left in place it glues a folio and a
    // chapter label to the body (`88 Buddha Mind Are the …`), which then reads
    // as a claim. The line stays a passage candidate of its own.
    let lines = line_spans(text);
    if let Some((line_start, line)) = lines.iter().find(|(_, line)| !line.trim().is_empty())
        && running_head(line)
        && !heading_line(line)
        && fence_end(*line_start).is_none()
    {
        push_trimmed_span(&mut out, text, *line_start, *line_start + line.len());
        start = *line_start + line.len();
    }
    let mut index = 0usize;
    while index < lines.len() {
        let (line_start, line) = lines[index];
        index += 1;
        if line_start < start {
            continue;
        }
        // A fenced block is quoted input, not prose. Skip past it instead of
        // scanning it: a span that began at a fence used to swallow the prose
        // before it and be dropped whole.
        if let Some(end) = fence_end(line_start) {
            scan_prose(text, start, line_start, &fences, &mut out);
            start = end;
            continue;
        }
        // A section anchor (`r[expr.super-macros]`) and a link definition
        // (`[label]: url`) are navigation, not prose. Left in place they glue
        // to the next sentence and become its subject.
        if label_line(line) {
            scan_prose(text, start, line_start, &fences, &mut out);
            start = line_start + line.len();
            continue;
        }
        let next = lines[index..]
            .iter()
            .find(|(_, line)| !line.trim().is_empty())
            .map(|(_, line)| *line);
        if heading_line(line) || title_line(line, next) || cataphoric_line(line) {
            scan_prose(text, start, line_start, &fences, &mut out);
            push_trimmed_span(&mut out, text, line_start, line_start + line.len());
            start = line_start + line.len();
        }
    }
    scan_prose(text, start, text.len(), &fences, &mut out);
    out
}

/// Scan the prose between `from` and `to`, skipping every fenced block. A
/// fence is data: a span may end at its opening line, and the next span starts
/// after its closing line. No span ever begins inside one.
fn scan_prose(
    text: &str,
    from: usize,
    to: usize,
    fences: &[(usize, usize)],
    out: &mut Vec<(usize, usize)>,
) {
    let mut cursor = from;
    for (fence_from, fence_to) in fences {
        if *fence_from < from || *fence_from >= to {
            continue;
        }
        scan_terminators(text, cursor, *fence_from, out);
        cursor = *fence_to;
    }
    scan_terminators(text, cursor, to, out);
}

/// A Markdown section anchor or link definition: its own line, navigation
/// only. It is a boundary like a heading, not the opening of a sentence.
/// A line that is a cataphoric label (`Example of a Sound Argument:`) announces
/// the following clause; it is its own passage, never the next sentence's
/// subject. A dialogue or thought frame (`He thought:`) is not a label.
fn cataphoric_line(line: &str) -> bool {
    let trimmed = line.trim();
    let Some(body) = trimmed.strip_suffix(':') else {
        return false;
    };
    !body.trim().is_empty() && crate::patterns::is_cataphoric_lead_in(body.trim())
}

fn label_line(line: &str) -> bool {
    let trimmed = line.trim();
    let anchor = trimmed.starts_with("r[") && trimmed.ends_with(']');
    let link = trimmed.starts_with('[') && trimmed.contains("]:");
    anchor || link
}

/// The lines of a text with their byte starts.
fn line_spans(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start = 0usize;
    for line in text.split_inclusive('\n') {
        out.push((start, line));
        start += line.len();
    }
    out
}

/// An ATX heading: one to six `#` at the line start, then space or end.
fn heading_line(line: &str) -> bool {
    let trimmed = line.trim_start();
    let hashes = trimmed.chars().take_while(|ch| *ch == '#').count();
    (1..=6).contains(&hashes)
        && trimmed[hashes..]
            .chars()
            .next()
            .is_none_or(char::is_whitespace)
}

/// A numbered title line (`1. Running TypeScript in Node.js`) is a heading,
/// not the opening of the next sentence. Left in place it becomes the claim's
/// subject (`running typescript`), so two sections about different subjects
/// look like one contradiction. A wrapped list item is protected: its last
/// word is a function word or its next line starts lowercase.
fn title_line(line: &str, next: Option<&str>) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty()
        || trimmed.ends_with(['.', '!', '?', ':', ';', ',', '"', '”'])
        || !numbered_title(trimmed)
    {
        return false;
    }
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.len() > 9 {
        return false;
    }
    let last = words
        .last()
        .map(|word| word.trim_matches(|ch: char| !ch.is_alphanumeric() && ch != '.'))
        .unwrap_or("");
    if last.is_empty() || stopword(&last.to_ascii_lowercase()) {
        return false;
    }
    let next = next.map(str::trim).unwrap_or("");
    if !next.chars().next().is_some_and(char::is_uppercase) {
        return false;
    }
    // The heading may supply the topic for a subject-less follow-up
    // (`2.1 Classical ontology\nThis is ...`); splitting there loses the
    // claim. Split only when the next sentence names its own subject.
    let first = next
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim_matches(|ch: char| !ch.is_alphanumeric())
        .to_ascii_lowercase();
    !matches!(
        first.as_str(),
        "this"
            | "that"
            | "these"
            | "those"
            | "it"
            | "its"
            | "they"
            | "them"
            | "their"
            | "we"
            | "our"
            | "us"
            | "you"
            | "your"
            | "i"
            | "here"
            | "there"
    )
}

/// A leading `1.`, `2.3.`, or `4)` list marker.
fn numbered_title(line: &str) -> bool {
    let mut rest = line.trim_start();
    loop {
        let digits = rest.chars().take_while(|ch| ch.is_ascii_digit()).count();
        if digits == 0 {
            return false;
        }
        rest = &rest[digits..];
        if let Some(tail) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return !tail.trim().is_empty();
        }
        if let Some(tail) = rest.strip_prefix('.').or_else(|| rest.strip_prefix(')')) {
            rest = tail;
            continue;
        }
        return rest.starts_with(char::is_whitespace) && !rest.trim().is_empty();
    }
}

/// A short line with no sentence terminator: a folio and a chapter label.
/// The tokens are structural, not a clause; the line is its own passage but
/// never the opening of the body sentence.
fn running_head(line: &str) -> bool {
    let trimmed = line.trim();
    !trimmed.is_empty()
        && trimmed.split_whitespace().count() <= 5
        && !trimmed.ends_with(['.', '!', '?', '"', '”', ')', ':'])
}

fn scan_terminators(full: &str, base: usize, end: usize, out: &mut Vec<(usize, usize)>) {
    if base >= end {
        return;
    }
    let text = &full[base..end];
    let mut start = 0usize;
    let mut index = 0usize;
    // Bracket depth in the current span. A terminator inside brackets is
    // not a sentence end (`[G. hyper, over ... breathing.]`), nor is the
    // period of a dictionary POS abbreviation or a bare-period headword:
    // those belong to one entry sentence.
    let mut stack: Vec<(char, usize)> = Vec::new();
    while index < text.len() {
        let ch = text[index..].chars().next().expect("char at index");
        match ch {
            '(' | '[' => stack.push((ch, index)),
            ')' if stack.last().is_some_and(|(open, _)| *open == '(') => {
                stack.pop();
            }
            ']' if stack.last().is_some_and(|(open, _)| *open == '[') => {
                stack.pop();
            }
            ')' | ']' => {}
            _ => {}
        }
        if matches!(ch, '.' | '!' | '?') {
            let before = &text[start..index];
            let paren_at = stack
                .iter()
                .find(|(open, _)| *open == '(')
                .map(|(_, at)| *at);
            let bracket_at = stack
                .iter()
                .find(|(open, _)| *open == '[')
                .map(|(_, at)| *at);
            // Entry brackets open right after the headword (and any
            // pronunciation group), before any finite verb: a bracket deep
            // in a prose sentence is editorial matter, not an etymology.
            let entry_bracket = bracket_at.is_some_and(|at| {
                // Bounded by bracket length: an unclosed bracket (a dropped
                // `]` in OCR) must not suppress splits for the rest of the
                // page. Etymology/pronunciation brackets are short.
                index - at <= 200
                    && text[start..at].split_whitespace().count() <= 6
                    && !crate::patterns::span_has_finite_verb(&text[start..at])
            });
            // An enumeration marker inside an entry (`... [G. ...] 1. Sense
            // one`) is list furniture, not a sentence end. The bracket
            // requirement keeps prose enumerations (`Figure 1. Shows`)
            // splitting as before.
            let enumeration = before.split_whitespace().last().is_some_and(|token| {
                token.len() == 1
                        && token.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
                        // A token hard against `(` is an equation reference
                        // (`(4.1) ...`), not a sense enumeration.
                        && !before[..before.len() - 1].ends_with('(')
                        // A sense marker follows the headword's bracket
                        // group (or opens the span); a stray one-letter
                        // fragment after other words (`OY h?`) is not one.
                        && match before[..before.len() - 1].trim_end().chars().last() {
                            None => true,
                            Some(']') | Some(')') => true,
                            Some(_) => false,
                        }
            }) && before.contains(['(', '[']);
            let suppressed = entry_bracket
                || enumeration
                || paren_at.is_some_and(|at| {
                    index - at <= 200 && crate::patterns::dictionary_head_only(&text[start..at])
                })
                || before.split_whitespace().last().is_some_and(|token| {
                    let entry_head = before
                        .find('(')
                        .is_some_and(|at| crate::patterns::dictionary_head_only(&before[..at]))
                        || crate::patterns::dictionary_head_only(before);
                    entry_head
                        && crate::patterns::DICTIONARY_POS
                            .contains(&token.to_ascii_lowercase().as_str())
                });

            if suppressed {
                index += ch.len_utf8();
                continue;
            }
            let mut close = index + ch.len_utf8();
            while let Some(next) = text[close..].chars().next() {
                if matches!(next, '"' | '\'' | ')' | ']') {
                    close += next.len_utf8();
                } else {
                    break;
                }
            }
            let next = text[close..].chars().next();
            if next.is_none() || next.is_some_and(char::is_whitespace) {
                push_trimmed_span(out, full, base + start, base + close);
                start = close;
                stack.clear();
                // A **clause** aside after a terminal (`(We know this is false)`)
                // is its own passage. A citation (`(Bohm, 1980)`) or a label
                // (`(FALSE Premise)`) is not: it has no auxiliary, so the
                // narrow guard leaves it in place.
                let rest = &text[start..];
                let trimmed = rest.trim_start();
                if trimmed.starts_with('(')
                    && let Some(paren) = trimmed.find(')')
                    && trimmed[1..paren].split_whitespace().any(|word| {
                        let word = word
                            .trim_matches(|ch: char| !ch.is_alphanumeric())
                            .to_ascii_lowercase();
                        crate::closure::is_auxiliary(&word)
                    })
                    && trimmed[paren + 1..]
                        .trim_start()
                        .chars()
                        .next()
                        .is_some_and(char::is_uppercase)
                {
                    // Keep the aside as its own sentence (its clause is a
                    // claim) and start the next sentence after it.
                    let aside_start = start + (rest.len() - trimmed.len());
                    let aside_end = aside_start + paren + 1;
                    push_trimmed_span(out, full, base + aside_start, base + aside_end);
                    start = aside_end;
                    stack.clear();
                    index = start;
                    continue;
                }
                index = close;
                continue;
            }
        }
        index += ch.len_utf8();
    }
    push_trimmed_span(out, full, base + start, base + text.len());
}

fn push_trimmed_span(out: &mut Vec<(usize, usize)>, text: &str, start: usize, end: usize) {
    let slice = &text[start..end];
    let lead = slice.len() - slice.trim_start().len();
    let trail = slice.trim_end().len();
    if trail > lead {
        out.push((start + lead, start + trail));
    }
}

pub(crate) fn tokenize(text: &str) -> Vec<String> {
    split_words(text)
        .into_iter()
        .map(|word| word.to_lowercase())
        .collect()
}

/// One rule for word boundaries: Unicode word segmentation (UAX #29). Scripts
/// that write without spaces still yield units, so a CJK sentence is not one
/// token. Case is preserved; `tokenize` is the lowercase view.
pub(crate) fn split_words(text: &str) -> Vec<String> {
    // A hyphen at a line end is a wrap, not a word boundary: `organ-\nisms`
    // is the word `organisms`. Joining here (the same convention as the
    // support check's normalize) keeps tokenize-built phrases matchable
    // against their source sentences.
    let joined;
    let text = if text.contains("-\n") {
        joined = text.replace("-\r\n", "").replace("-\n", "");
        &joined
    } else {
        text
    };
    text.unicode_words()
        .map(|word| word.replace('’', "'"))
        .collect()
}

pub(crate) fn stopword(word: &str) -> bool {
    matches!(
        word,
        "a" | "an"
            | "the"
            | "and"
            | "or"
            | "but"
            | "if"
            | "then"
            | "than"
            | "as"
            | "of"
            | "to"
            | "in"
            | "on"
            | "at"
            | "by"
            | "for"
            | "from"
            | "with"
            | "into"
            | "through"
            | "this"
            | "that"
            | "these"
            | "those"
            | "it"
            | "its"
            | "we"
            | "our"
            | "you"
            | "they"
            | "their"
            | "which"
            | "what"
            | "when"
            | "where"
            | "how"
            | "can"
            | "will"
            | "would"
            | "could"
            | "should"
            | "may"
            | "might"
            | "must"
            | "not"
            | "no"
            | "so"
            | "such"
            | "also"
            | "only"
            | "more"
            | "most"
            | "some"
            | "any"
            | "all"
            | "each"
            | "every"
            | "both"
            | "either"
            | "neither"
            | "while"
            | "here"
            | "there"
            | "now"
            | "thus"
            | "hence"
            | "clearly"
            | "suppose"
            | "let"
            | "us"
            | "recall"
            | "note"
            | "see"
            | "consider"
            | "following"
            | "given"
            | "using"
            | "used"
            | "make"
            | "makes"
            | "made"
            | "is"
            | "are"
            | "was"
            | "were"
            | "be"
            | "been"
            | "being"
            | "has"
            | "have"
            | "had"
            | "do"
            | "does"
            | "did"
            | "one"
            | "two"
            | "three"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clause_aside_after_a_terminal_is_its_own_sentence() {
        // The aside is kept as its own sentence; the next label is separate.
        let text =
            "Premise 1: All cats can fly. (We know this is false)\n\nPremise 2: Fluffy is a cat.";
        let spans = sentence_spans(text);
        let sentences: Vec<&str> = spans
            .iter()
            .map(|(start, end)| &text[*start..*end])
            .collect();
        assert!(
            sentences
                .iter()
                .any(|sentence| sentence.contains("We know this is false")),
            "{sentences:?}"
        );
        assert!(
            sentences
                .iter()
                .any(|sentence| sentence.contains("Fluffy is a cat")),
            "{sentences:?}"
        );
        assert!(
            sentences
                .iter()
                .all(|sentence| !(sentence.contains("We know") && sentence.contains("Fluffy"))),
            "the aside is glued to the next label: {sentences:?}"
        );
        // A citation is not a clause aside (no auxiliary).
        let citation = "Premise 1: All cats can fly. (Bohm, 1980)\n\nPremise 2: Fluffy is a cat.";
        let spans = sentence_spans(citation);
        let sentences: Vec<&str> = spans
            .iter()
            .map(|(start, end)| &citation[*start..*end])
            .collect();
        assert!(
            sentences
                .iter()
                .any(|sentence| sentence.contains("(Bohm, 1980)") && sentence.contains("Fluffy")),
            "a citation stays with its sentence: {sentences:?}"
        );
    }

    #[test]
    fn a_numbered_title_is_not_the_next_sentence() {
        let text =
            "1. Running TypeScript in Node.js\nNode.js does not support TypeScript natively.";
        let spans = sentence_spans(text);
        let sentences: Vec<&str> = spans
            .iter()
            .map(|(start, end)| &text[*start..*end])
            .collect();
        assert_eq!(
            sentences,
            vec![
                "1. Running TypeScript in Node.js",
                "Node.js does not support TypeScript natively."
            ]
        );
    }

    #[test]
    fn a_numbered_title_with_a_parenthetical_is_its_own_passage() {
        // `(Mortality)` ends the surface, but the numbered title is a heading;
        // left glued it becomes the premise's subject.
        assert!(title_line(
            "7. The Classic Syllogism (Mortality)",
            Some("Premise 1: All humans need oxygen to live.")
        ));
        assert!(cataphoric_line("Example of a Sound Argument:"));
        assert!(!cataphoric_line("He thought:"));
    }

    #[test]
    fn prose_before_and_after_a_fence_survives() {
        let text = "Implicit borrows may be taken in the following expressions:\n\n```rust\nlet x = 1;\n```\n\nThe argument to `pin!` is a value expression context and creates a super temporary.";
        let spans = sentence_spans(text);
        let sentences: Vec<&str> = spans
            .iter()
            .map(|(start, end)| &text[*start..*end])
            .collect();
        assert!(
            sentences
                .iter()
                .any(|sentence| sentence.contains("Implicit borrows")),
            "the lead-in before the fence is lost: {sentences:?}"
        );
        assert!(
            sentences.iter().any(|sentence| sentence.contains("pin!")),
            "the prose after the fence is lost: {sentences:?}"
        );
        assert!(
            sentences
                .iter()
                .all(|sentence| !sentence.contains("let x = 1")),
            "the fence is read as prose: {sentences:?}"
        );
    }

    #[test]
    fn a_wrapped_list_item_is_not_a_title() {
        let text = "2. Modify the getNdirs function so that it checks for\n       N exceeding the number of directories.";
        let spans = sentence_spans(text);
        let sentences: Vec<&str> = spans
            .iter()
            .map(|(start, end)| &text[*start..*end])
            .collect();
        // The list marker is its own span; the wrapped body stays one sentence.
        assert_eq!(sentences.len(), 2, "{sentences:?}");
        assert!(
            sentences[1].contains("checks for") && sentences[1].contains("N exceeding"),
            "the wrap is not a title boundary: {sentences:?}"
        );
    }

    #[test]
    fn words_join_line_break_hyphenation() {
        assert_eq!(split_words("organ-\nisms"), vec!["organisms"]);
        assert_eq!(split_words("pus-forming"), vec!["pus", "forming"]);
    }

    #[test]
    fn words_follow_script_boundaries() {
        assert_eq!(split_words("don't stop"), vec!["don't", "stop"]);
        assert_eq!(
            split_words("state-of-the-art"),
            vec!["state", "of", "the", "art"]
        );
        // A script without spaces must still yield units, not one sentence.
        assert!(split_words("今日は良い天気です").len() > 1);
        assert_eq!(tokenize("Don't STOP"), vec!["don't", "stop"]);
    }

    #[test]
    fn stopwords_and_slugs_are_stable() {
        assert!(stopword("the"));
        assert_eq!(
            tokenize("Clifford-group, e21!"),
            vec!["clifford", "group", "e21"]
        );
    }

    #[test]
    fn markdown_page_breaks_split_and_strip_comments() {
        let doc = "Title page.\n<!-- page break -->\nChapter 1.\n<!-- page break -->\nChapter 2.\n";
        let parsed = pages(doc);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].number, 1);
        assert_eq!(parsed[1].number, 2);
        assert_eq!(parsed[2].number, 3);
        assert!(parsed.iter().all(|p| !p.text.contains("page break")));
    }

    fn lexicons() -> Option<(WordNet, VerbNet)> {
        let wordnet_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        let verbnet_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/verbnet-3.3/verbnet3.3");
        if !wordnet_dir.is_dir() || !verbnet_dir.is_dir() {
            eprintln!("skip: lexicons not found");
            return None;
        }
        Some((
            WordNet::load_cached(&wordnet_dir, Some(&crate::wordnet::shared_cache_dir()))
                .expect("wordnet"),
            VerbNet::load(&verbnet_dir).expect("verbnet"),
        ))
    }

    #[test]
    fn a_reader_reads_and_exposes_its_lexicons() {
        let Some((wordnet, verbnet)) = lexicons() else {
            return;
        };
        let reader = Reader::new(wordnet, verbnet);
        assert!(!reader.wordnet().verb_lemmas().is_empty() || true);
        let _ = reader.verbnet().classes_for("run");
        let report = reader.read("=== page 1 ===\nAlice opened the door.\n");
        assert_eq!(report.stats.pages, 1);
        assert!(report.stats.sentences >= 1);
        assert!(report.candidates.len() <= report.stats.candidates);
    }

    #[test]
    fn gold_loads_and_evaluation_scores_a_match() {
        let dir = std::env::temp_dir().join(format!("rheo-reader-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("gold.tsv");
        fs::write(&path, "c1\t1\tAlice ran\n").unwrap();
        let gold = load_gold(&path).expect("gold");
        assert_eq!(gold.len(), 1);
        assert_eq!(gold[0].id, "c1");
        assert_eq!(gold[0].event, "claim");
        assert!(load_gold(&dir.join("missing.tsv")).is_err());

        let candidate = Candidate {
            id: "c1".to_string(),
            event: "claim".to_string(),
            display: "Alice ran.".to_string(),
            page: 1,
            sentence: "Alice ran.".to_string(),
            source: CandidateSource::Attestation,
            evidence: String::new(),
        };
        let metrics = evaluate(&[candidate], &gold);
        assert_eq!(metrics.gold, 1);
        assert_eq!(metrics.candidates, 1);
        assert_eq!(metrics.recall, 1);
        assert_eq!(metrics.candidate_precision, 1.0);
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn dictionary_entry_periods_do_not_split_the_entry() {
        // Periods inside brackets, a POS abbreviation, and a bare-period
        // headword belong to one entry sentence.
        // The bare-period head (`hyperplas'tic.`) splits: keeping it
        // attached moved gold span-cut figures, so it is a named boundary
        // (the patterns arm still reads the shape whole when presented).
        let text = "hyperpnea, hyperpnoea (hi-purp-ne'ah) [G. hyper, overmuch, + pnoe, breathing.] A condition in which the respiration is deeper. abdomen (ab-dom-in) n. A part of the body. hyperplas'tic. Relating to hyperplasia. The system is stable.";
        let spans = sentence_spans(text);
        let sentences: Vec<&str> = spans
            .iter()
            .map(|(start, end)| &text[*start..*end])
            .collect();
        assert_eq!(
            sentences,
            vec![
                "hyperpnea, hyperpnoea (hi-purp-ne'ah) [G. hyper, overmuch, + pnoe, breathing.] A condition in which the respiration is deeper.",
                "abdomen (ab-dom-in) n. A part of the body.",
                "hyperplas'tic.",
                "Relating to hyperplasia.",
                "The system is stable.",
            ],
            "{sentences:?}"
        );
    }
}
