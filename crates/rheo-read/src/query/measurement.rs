//! Measurement questions over document prose.
//!
//! `How long is the table top?` finds a sentence that names the subject and a
//! number with a unit, preferring the sentence where the dimension word sits
//! next to the number. It is a span answer, not a converted quantity: `42
//! inches` is returned exactly as written.

use crate::reader::{pages, sentences};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dimension {
    Long,
    Wide,
    High,
    Large,
    Heavy,
    Deep,
}

impl Dimension {
    fn words(self) -> &'static [&'static str] {
        match self {
            Self::Long => &["long", "length", "longer"],
            Self::Wide => &["wide", "width", "across"],
            Self::High => &["high", "height", "tall"],
            Self::Large => &["large", "size", "diameter"],
            Self::Heavy => &["heavy", "weight", "weighs"],
            Self::Deep => &["deep", "depth"],
        }
    }

    fn length(self) -> bool {
        !matches!(self, Self::Heavy)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    pub subject: String,
    pub dimension: Dimension,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measurement {
    pub subject: String,
    pub value: String,
    pub unit: String,
    pub page: usize,
    pub sentence: String,
}

impl Measurement {
    pub fn display(&self) -> String {
        format!("{} {}", self.value, self.unit)
    }
}

/// `None` when the question is not a measurement question.
pub fn parse(question: &str) -> Option<Query> {
    let text = question.trim().trim_end_matches('?').trim().to_lowercase();
    let (subject, dimension) = if let Some(rest) = text.strip_prefix("how ") {
        let (word, rest) = rest.split_once(' ')?;
        let dimension = match word {
            "long" => Dimension::Long,
            "wide" => Dimension::Wide,
            "high" | "tall" => Dimension::High,
            "large" => Dimension::Large,
            "heavy" => Dimension::Heavy,
            "deep" => Dimension::Deep,
            _ => return None,
        };
        let rest = rest
            .strip_prefix("is ")
            .or_else(|| rest.strip_prefix("are "))?;
        (rest, dimension)
    } else if let Some(rest) = text
        .strip_prefix("what does ")
        .and_then(|rest| rest.strip_suffix(" weigh"))
        .or_else(|| {
            text.strip_prefix("how much does ")
                .and_then(|rest| rest.strip_suffix(" weigh"))
        })
    {
        (rest, Dimension::Heavy)
    } else {
        let rest = text
            .strip_prefix("what is the ")
            .or_else(|| text.strip_prefix("what is "))?;
        let (word, rest) = rest.split_once(' ')?;
        let dimension = match word {
            "length" => Dimension::Long,
            "width" => Dimension::Wide,
            "height" => Dimension::High,
            "size" => Dimension::Large,
            "weight" => Dimension::Heavy,
            "depth" => Dimension::Deep,
            _ => return None,
        };
        let rest = rest.strip_prefix("of ")?;
        (rest, dimension)
    };
    let subject = strip_article(subject.trim());
    if subject.is_empty()
        || subject.split_whitespace().any(|word| {
            matches!(
                word,
                "did"
                    | "does"
                    | "do"
                    | "was"
                    | "were"
                    | "has"
                    | "have"
                    | "had"
                    | "will"
                    | "would"
                    | "can"
                    | "could"
                    | "should"
            )
        })
    {
        return None;
    }
    Some(Query {
        subject: subject.to_string(),
        dimension,
    })
}

fn strip_article(text: &str) -> &str {
    for article in ["the ", "a ", "an "] {
        if let Some(rest) = text.strip_prefix(article) {
            return rest;
        }
    }
    text
}

/// Find the best measurement sentence. `None` when no sentence names the
/// subject with a number and a unit.
pub fn find(document: &str, query: &Query) -> Option<Measurement> {
    let subject = query.subject.to_lowercase();
    let subject_tokens: Vec<&str> = subject.split_whitespace().collect();
    let head = subject_tokens.last().copied().unwrap_or("");
    let mut best: Option<(i32, usize, Measurement)> = None;
    for page in pages(document) {
        for sentence in sentences(&page.text) {
            let lower = normalize(&sentence);
            if lower.contains("contents") {
                continue;
            }
            let present = subject_tokens
                .iter()
                .filter(|token| lower.split_whitespace().any(|word| word == **token))
                .count();
            if present == 0 {
                continue;
            }
            let subject_score = if lower.contains(&subject) {
                6
            } else {
                present as i32 * 2 + i32::from(lower.split_whitespace().any(|word| word == head))
            };
            for candidate in candidates(&sentence) {
                let dimension_near = near_dimension(&sentence, candidate.at, query.dimension);
                // `large` is a fallback; `long`/`wide`/`high`/`deep` need the
                // dimension word or a later `length` sentence wins.
                if !matches!(query.dimension, Dimension::Large) && !dimension_near {
                    continue;
                }
                let family = if query.dimension.length() {
                    is_length(&candidate.unit)
                } else {
                    is_mass(&candidate.unit)
                };
                if !family {
                    continue;
                }
                let score = subject_score * 2 + i32::from(dimension_near) * 3 + 1;
                let measurement = Measurement {
                    subject: query.subject.clone(),
                    value: candidate.value,
                    unit: candidate.unit,
                    page: page.number,
                    sentence: crate::query::clean(&sentence),
                };
                if best.as_ref().is_none_or(|(best_score, best_page, _)| {
                    score > *best_score || (score == *best_score && page.number < *best_page)
                }) {
                    best = Some((score, page.number, measurement));
                }
            }
        }
    }
    best.map(|(_, _, measurement)| measurement)
}

struct Candidate {
    value: String,
    unit: String,
    at: usize,
}

fn candidates(sentence: &str) -> Vec<Candidate> {
    let words: Vec<&str> = sentence.split_whitespace().collect();
    let mut out = Vec::new();
    for (at, word) in words.iter().enumerate() {
        let value =
            word.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '.' && ch != '/');
        if value.is_empty() || rheo_math::parse(value).is_err() {
            continue;
        }
        // `42-inch` keeps the unit in the same token.
        if let Some((_, unit)) = word
            .trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '-' && ch != '.')
            .split_once('-')
            .filter(|(head, _)| head == &value)
            && let Some(unit) = unit_word(unit)
        {
            out.push(Candidate {
                value: value.to_string(),
                unit,
                at,
            });
            continue;
        }
        let Some(unit) = words.get(at + 1).and_then(|word| unit_word(word)) else {
            continue;
        };
        out.push(Candidate {
            value: value.to_string(),
            unit,
            at,
        });
    }
    out
}

fn unit_word(word: &str) -> Option<String> {
    let word = word
        .trim_matches(|ch: char| !ch.is_ascii_alphanumeric())
        .to_lowercase();
    Some(match word.as_str() {
        "inch" | "inches" | "in" => "inches".to_string(),
        "foot" | "feet" | "ft" => "feet".to_string(),
        "yard" | "yards" | "yd" => "yards".to_string(),
        "meter" | "meters" | "metre" | "metres" | "m" => "meters".to_string(),
        "pound" | "pounds" | "lb" | "lbs" => "pounds".to_string(),
        "ounce" | "ounces" | "oz" => "ounces".to_string(),
        "kilogram" | "kilograms" | "kg" => "kilograms".to_string(),
        "gram" | "grams" | "g" => "grams".to_string(),
        "milligram" | "milligrams" | "mg" => "milligrams".to_string(),
        "tonne" | "tonnes" | "ton" | "tons" | "t" => "tonnes".to_string(),
        _ => return None,
    })
}

fn is_length(unit: &str) -> bool {
    matches!(unit, "inches" | "feet" | "yards" | "meters")
}

fn is_mass(unit: &str) -> bool {
    matches!(
        unit,
        "pounds" | "ounces" | "kilograms" | "grams" | "milligrams" | "tonnes"
    )
}

fn near_dimension(sentence: &str, at: usize, dimension: Dimension) -> bool {
    let words: Vec<String> = sentence
        .split_whitespace()
        .map(|word| {
            word.trim_matches(|ch: char| !ch.is_ascii_alphanumeric())
                .to_lowercase()
        })
        .collect();
    let start = at.saturating_sub(3);
    let end = (at + 4).min(words.len());
    words[start..end]
        .iter()
        .any(|word| dimension.words().contains(&word.as_str()))
}

fn normalize(sentence: &str) -> String {
    sentence
        .split_whitespace()
        .map(|word| {
            word.trim_matches(|ch: char| !ch.is_ascii_alphanumeric())
                .to_lowercase()
        })
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_measurement_forms() {
        assert_eq!(
            parse("How long is the table top?"),
            Some(Query {
                subject: "table top".to_string(),
                dimension: Dimension::Long
            })
        );
        assert_eq!(
            parse("What is the width of the facing boards?"),
            Some(Query {
                subject: "facing boards".to_string(),
                dimension: Dimension::Wide
            })
        );
        assert!(parse("How long did Paul live?").is_none());
        assert!(parse("Who saw Alia?").is_none());
        assert_eq!(
            parse("What does the liver weigh?"),
            Some(Query {
                subject: "liver".to_string(),
                dimension: Dimension::Heavy
            })
        );
        assert_eq!(
            parse("What is the weight of the liver?"),
            Some(Query {
                subject: "liver".to_string(),
                dimension: Dimension::Heavy
            })
        );
    }

    #[test]
    fn finds_a_number_with_a_unit() {
        let document = "=== page 1 ===\nthe table is 42 inches long.\n=== page 2 ===\nthe board is 7 inches wide.\n";
        let query = parse("How long is the table?").unwrap();
        let found = find(document, &query).unwrap();
        assert_eq!(found.value, "42");
        assert_eq!(found.unit, "inches");
        assert_eq!(found.page, 1);
    }

    #[test]
    fn finds_a_metric_mass_with_a_unit() {
        let document = "The liver weighs 1.5 kg.";
        let query = parse("What is the weight of the liver?").unwrap();
        let found = find(document, &query).unwrap();
        assert_eq!(found.value, "1.5");
        assert_eq!(found.unit, "kilograms");
        assert_eq!(found.page, 1);
    }

    #[test]
    fn a_measurement_displays_value_and_unit() {
        let measurement = Measurement {
            subject: "shelf".to_string(),
            value: "5".to_string(),
            unit: "kg".to_string(),
            page: 1,
            sentence: "The shelf weighs 5 kg.".to_string(),
        };
        assert_eq!(measurement.display(), "5 kg");
    }
}
