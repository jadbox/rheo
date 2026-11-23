//! Whole-document field: a derived view of the ledger per region.
//!
//! The field is not a store. It is recomputed from the index, the graph, and
//! the detected structure. A region is a chapter/section when the document has
//! numbered headings, otherwise a page whose first line is a heading. The field
//! ranks attested rows; it never invents a binding.

use crate::graph::GraphReport;
use crate::index::IndexReport;
use crate::reader::pages;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RosterEntry {
    pub id: String,
    pub display: String,
    pub mentions: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefinitionSite {
    pub term: String,
    pub page: usize,
    pub sentence: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    /// The chapter/section/page title; empty when the first line is prose.
    pub title: String,
    pub start: usize,
    pub end: usize,
    pub roster: Vec<RosterEntry>,
    pub kinds: BTreeMap<String, usize>,
    pub claims: usize,
    pub definitions: Vec<DefinitionSite>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldReport {
    pub regions: Vec<Region>,
    page_region: BTreeMap<usize, usize>,
}

impl FieldReport {
    pub fn build(index: &IndexReport, graph: &GraphReport, document: &str) -> Self {
        let pages = pages(document);
        let mut regions: Vec<Region> = Vec::new();
        if index.structure.is_empty() {
            for page in &pages {
                regions.push(Region {
                    title: page_title(&page.text).unwrap_or_default(),
                    start: page.number,
                    end: page.number,
                    roster: Vec::new(),
                    kinds: BTreeMap::new(),
                    claims: 0,
                    definitions: Vec::new(),
                });
            }
        } else {
            for scope in &index.structure {
                regions.push(Region {
                    title: scope.title.clone(),
                    start: scope.start,
                    end: scope.end,
                    roster: Vec::new(),
                    kinds: BTreeMap::new(),
                    claims: 0,
                    definitions: Vec::new(),
                });
            }
            // A page before the first heading or after the last is still a
            // region; it has no title.
            for page in &pages {
                if regions
                    .iter()
                    .all(|region| page.number < region.start || page.number > region.end)
                {
                    regions.push(Region {
                        title: page_title(&page.text).unwrap_or_default(),
                        start: page.number,
                        end: page.number,
                        roster: Vec::new(),
                        kinds: BTreeMap::new(),
                        claims: 0,
                        definitions: Vec::new(),
                    });
                }
            }
            regions.sort_by_key(|region| region.start);
        }

        // One pass over the ledger: page -> entity counts, kinds, claims, and
        // definition sites. A region then reads only its own pages.
        let mut entity_pages: BTreeMap<usize, BTreeMap<String, usize>> = BTreeMap::new();
        let mut display_by_id: BTreeMap<String, String> = BTreeMap::new();
        for entity in index.admitted() {
            display_by_id.insert(entity.id.clone(), entity.display.clone());
            for mention in &entity.mentions {
                *entity_pages
                    .entry(mention.page)
                    .or_default()
                    .entry(entity.id.clone())
                    .or_default() += 1;
            }
        }
        let mut kinds_by_page: BTreeMap<usize, BTreeMap<String, usize>> = BTreeMap::new();
        for event in graph.admitted() {
            *kinds_by_page
                .entry(event.page)
                .or_default()
                .entry(event.kind.clone())
                .or_default() += 1;
        }
        let mut claims_by_page: BTreeMap<usize, usize> = BTreeMap::new();
        let mut definitions_by_page: BTreeMap<usize, Vec<DefinitionSite>> = BTreeMap::new();
        for claim in &graph.claims {
            *claims_by_page.entry(claim.page).or_default() += 1;
            if claim.pattern == "definition" {
                definitions_by_page
                    .entry(claim.page)
                    .or_default()
                    .push(DefinitionSite {
                        term: claim.subject.clone(),
                        page: claim.page,
                        sentence: claim.sentence.clone(),
                    });
            }
        }

        for region in &mut regions {
            let mut roster: BTreeMap<String, usize> = BTreeMap::new();
            for page in region.start..=region.end {
                for (id, count) in entity_pages.get(&page).into_iter().flatten() {
                    *roster.entry(id.clone()).or_default() += count;
                }
                for (kind, count) in kinds_by_page.get(&page).into_iter().flatten() {
                    *region.kinds.entry(kind.clone()).or_default() += count;
                }
                region.claims += claims_by_page.get(&page).copied().unwrap_or(0);
                if let Some(sites) = definitions_by_page.get(&page) {
                    region.definitions.extend(sites.iter().cloned());
                }
            }
            let mut roster: Vec<RosterEntry> = roster
                .into_iter()
                .filter_map(|(id, mentions)| {
                    display_by_id.get(&id).map(|display| RosterEntry {
                        id,
                        display: display.clone(),
                        mentions,
                    })
                })
                .collect();
            roster.sort_by(|left, right| {
                right
                    .mentions
                    .cmp(&left.mentions)
                    .then(left.id.cmp(&right.id))
            });
            region.roster = roster;
        }

        let mut page_region = BTreeMap::new();
        for (at, region) in regions.iter().enumerate() {
            for page in region.start..=region.end {
                page_region.insert(page, at);
            }
        }
        Self {
            regions,
            page_region,
        }
    }

    pub fn region(&self, page: usize) -> Option<&Region> {
        self.page_region
            .get(&page)
            .and_then(|at| self.regions.get(*at))
    }

    pub fn title_of(&self, page: usize) -> &str {
        self.region(page)
            .map(|region| region.title.as_str())
            .unwrap_or("")
    }

    /// A definition in a region whose title names the term is stronger than a
    /// later contextual usage. `Traits: Defining Shared Behavior` outranks a
    /// sentence in a mock-object section.
    pub fn definition_scope_bonus(&self, term: &str, page: usize) -> i32 {
        let title = self.title_of(page).to_lowercase();
        let term = term.to_lowercase();
        if title.is_empty() || term.is_empty() {
            return 0;
        }
        let plural = format!("{term}s");
        let lead = title == term
            || title == plural
            || title.starts_with(&format!("{term} "))
            || title.starts_with(&format!("{term}:"))
            || title.starts_with(&format!("{plural} "))
            || title.starts_with(&format!("{plural}:"))
            || title.starts_with(&format!("the {term}"))
            || title.starts_with(&format!("the {plural}"));
        let mut bonus = if lead {
            4
        } else if title.contains(&term) {
            1
        } else {
            0
        };
        if title.contains("defining")
            || title.contains("introduction")
            || title.starts_with("what is")
        {
            bonus += 3;
        }
        bonus
    }
}

/// A page's first non-empty line is a title when it is short, starts with a
/// capital, and has no terminal punctuation or code/markup characters. A
/// continuation line is not a title.
fn page_title(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let words = line.split_whitespace().count();
    if words == 0 || words > 12 {
        return None;
    }
    if !line.chars().next().is_some_and(|ch| ch.is_uppercase()) {
        return None;
    }
    if line
        .chars()
        .last()
        .is_some_and(|ch| matches!(ch, '.' | '!' | '?' | ',' | ';' | ':'))
    {
        return None;
    }
    if line
        .chars()
        .any(|ch| matches!(ch, '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>' | '='))
    {
        return None;
    }
    Some(line.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (String, IndexReport) {
        let text = "=== page 1 ===\nWidgets: Defining Shared Behavior\nA widget is a thing.\n\u{c}=== page 2 ===\nOther Notes\nA widget is used here.\n";
        let index = crate::index::build(text, None);
        (text.to_string(), index)
    }

    #[test]
    fn regions_are_derived_from_page_titles() {
        let (text, index) = fixture();
        let graph = GraphReport {
            document_hash: 0,
            events: Vec::new(),
            claims: Vec::new(),
        };
        let field = FieldReport::build(&index, &graph, &text);
        assert_eq!(field.regions.len(), 2);
        assert_eq!(field.title_of(1), "Widgets: Defining Shared Behavior");
        assert_eq!(field.title_of(2), "Other Notes");
        assert!(
            field.definition_scope_bonus("widget", 1) > field.definition_scope_bonus("widget", 2)
        );
        assert_eq!(field, FieldReport::build(&index, &graph, &text));
    }

    #[test]
    fn a_prose_first_line_is_not_a_title() {
        let text = "=== page 1 ===\nA widget is a thing.\n";
        let index = crate::index::build(text, None);
        let graph = GraphReport {
            document_hash: 0,
            events: Vec::new(),
            claims: Vec::new(),
        };
        let field = FieldReport::build(&index, &graph, text);
        assert_eq!(field.title_of(1), "");
        assert_eq!(field.definition_scope_bonus("widget", 1), 0);
    }
}
