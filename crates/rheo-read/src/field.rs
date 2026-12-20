//! Whole-document field: a derived view of the ledger per region.
//!
//! The field is not a store. It is recomputed from the index, the graph, and
//! the detected structure. A region is a chapter/section when the document has
//! numbered headings, otherwise a page whose first line is a heading. The field
//! ranks attested rows; it never invents a binding.

use crate::graph::GraphReport;
use crate::index::IndexReport;
use crate::reader::pages;
use rheo_reason::field::{Cell, Field};
use rheo_reason::field_views::FieldProjection;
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

fn field_report_cell(path: Vec<String>, label: impl Into<String>) -> Cell {
    Cell::new(path, label)
        .with_law("document_field:view")
        .with_contact(false)
}

impl FieldProjection for FieldReport {
    fn project_into(&self, field: &mut Field) {
        for (index, region) in self.regions.iter().enumerate() {
            let base = vec![
                "document_field".to_string(),
                "region".to_string(),
                index.to_string(),
            ];
            for (name, value) in [
                ("title", region.title.clone()),
                ("start", region.start.to_string()),
                ("end", region.end.to_string()),
                ("claims", region.claims.to_string()),
            ] {
                let mut path = base.clone();
                path.push(name.to_string());
                field.observe(field_report_cell(path, value));
            }
            for (at, entry) in region.roster.iter().enumerate() {
                for (name, value) in [
                    ("id", entry.id.clone()),
                    ("display", entry.display.clone()),
                    ("mentions", entry.mentions.to_string()),
                ] {
                    let mut path = base.clone();
                    path.push("roster".to_string());
                    path.push(at.to_string());
                    path.push(name.to_string());
                    field.observe(field_report_cell(path, value));
                }
            }
            for (kind, count) in &region.kinds {
                let mut path = base.clone();
                path.push("kind".to_string());
                path.push(kind.clone());
                field.observe(field_report_cell(path, count.to_string()));
            }
            for (at, site) in region.definitions.iter().enumerate() {
                for (name, value) in [
                    ("term", site.term.clone()),
                    ("page", site.page.to_string()),
                    ("sentence", site.sentence.clone()),
                ] {
                    let mut path = base.clone();
                    path.push("definition".to_string());
                    path.push(at.to_string());
                    path.push(name.to_string());
                    field.observe(field_report_cell(path, value));
                }
            }
        }
    }

    fn from_field(field: &Field) -> Result<Self, String> {
        let mut cells: BTreeMap<Vec<String>, &Cell> = BTreeMap::new();
        for (_, cell) in field.cells() {
            if cell.path.first().map(String::as_str) != Some("document_field") {
                continue;
            }
            if let Some(existing) = cells.insert(cell.path.clone(), cell)
                && existing.label != cell.label
            {
                return Err(format!(
                    "document field projection: conflicting cells at `{:?}`",
                    cell.path
                ));
            }
        }
        let mut indices = std::collections::BTreeSet::new();
        for path in cells.keys() {
            if path.get(1).map(String::as_str) == Some("region")
                && let Some(index) = path.get(2)
            {
                indices.insert(
                    index
                        .parse::<usize>()
                        .map_err(|_| format!("document field: invalid region index `{index}`"))?,
                );
            }
        }
        let mut regions = Vec::new();
        for index in 0..indices.len() {
            if !indices.contains(&index) {
                return Err(format!("document field: gap at region {index}"));
            }
            let base = vec![
                "document_field".to_string(),
                "region".to_string(),
                index.to_string(),
            ];
            let get = |suffix: &[&str]| -> Option<&str> {
                let mut path = base.clone();
                path.extend(suffix.iter().map(|part| (*part).to_string()));
                cells.get(&path).map(|cell| cell.label.as_str())
            };
            let required = |suffix: &[&str]| -> Result<&str, String> {
                get(suffix)
                    .ok_or_else(|| format!("document field: region {index} missing `{suffix:?}`"))
            };
            let mut roster: BTreeMap<usize, (String, String, usize)> = BTreeMap::new();
            let mut definitions: BTreeMap<usize, (String, usize, String)> = BTreeMap::new();
            let mut kinds = BTreeMap::new();
            for (path, cell) in &cells {
                if path.len() == 6
                    && path[0] == "document_field"
                    && path[1] == "region"
                    && path[2] == index.to_string()
                    && path[3] == "roster"
                {
                    let at = path[4]
                        .parse::<usize>()
                        .map_err(|_| "document field: invalid roster index".to_string())?;
                    let entry = roster.entry(at).or_default();
                    match path[5].as_str() {
                        "id" => entry.0 = cell.label.clone(),
                        "display" => entry.1 = cell.label.clone(),
                        "mentions" => {
                            entry.2 = cell.label.parse::<usize>().map_err(|_| {
                                "document field: invalid roster mentions".to_string()
                            })?;
                        }
                        other => {
                            return Err(format!("document field: unknown roster field `{other}`"));
                        }
                    }
                }
                if path.len() == 6
                    && path[0] == "document_field"
                    && path[1] == "region"
                    && path[2] == index.to_string()
                    && path[3] == "definition"
                {
                    let at = path[4]
                        .parse::<usize>()
                        .map_err(|_| "document field: invalid definition index".to_string())?;
                    let entry = definitions.entry(at).or_default();
                    match path[5].as_str() {
                        "term" => entry.0 = cell.label.clone(),
                        "page" => {
                            entry.1 = cell.label.parse::<usize>().map_err(|_| {
                                "document field: invalid definition page".to_string()
                            })?;
                        }
                        "sentence" => entry.2 = cell.label.clone(),
                        other => {
                            return Err(format!(
                                "document field: unknown definition field `{other}`"
                            ));
                        }
                    }
                }
                if path.len() == 5
                    && path[0] == "document_field"
                    && path[1] == "region"
                    && path[2] == index.to_string()
                    && path[3] == "kind"
                {
                    kinds.insert(
                        path[4].clone(),
                        cell.label
                            .parse::<usize>()
                            .map_err(|_| "document field: invalid kind count".to_string())?,
                    );
                }
            }
            let mut roster_values = Vec::new();
            for at in 0..roster.len() {
                let (id, display, mentions) = roster
                    .get(&at)
                    .cloned()
                    .ok_or_else(|| format!("document field: roster gap in region {index}"))?;
                roster_values.push(RosterEntry {
                    id,
                    display,
                    mentions,
                });
            }
            let mut definition_values = Vec::new();
            for at in 0..definitions.len() {
                let (term, page, sentence) = definitions
                    .get(&at)
                    .cloned()
                    .ok_or_else(|| format!("document field: definition gap in region {index}"))?;
                definition_values.push(DefinitionSite {
                    term,
                    page,
                    sentence,
                });
            }
            regions.push(Region {
                title: required(&["title"])?.to_string(),
                start: required(&["start"])?
                    .parse::<usize>()
                    .map_err(|_| "document field: invalid region start".to_string())?,
                end: required(&["end"])?
                    .parse::<usize>()
                    .map_err(|_| "document field: invalid region end".to_string())?,
                roster: roster_values,
                kinds,
                claims: required(&["claims"])?
                    .parse::<usize>()
                    .map_err(|_| "document field: invalid region claims".to_string())?,
                definitions: definition_values,
            });
        }
        let mut page_region = BTreeMap::new();
        for (at, region) in regions.iter().enumerate() {
            for page in region.start..=region.end {
                page_region.insert(page, at);
            }
        }
        Ok(Self {
            regions,
            page_region,
        })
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
    fn document_field_round_trips_through_the_shared_field_and_refuses_retraction() {
        let (text, index) = fixture();
        let graph = GraphReport {
            document_hash: 0,
            events: Vec::new(),
            claims: Vec::new(),
        };
        let report = FieldReport::build(&index, &graph, &text);
        let mut field = Field::new();
        report.project_into(&mut field);
        let replayed =
            FieldReport::from_field(&Field::replay(field.events())).expect("document field replay");
        assert_eq!(replayed, report);
        let key = field
            .cells()
            .find(|(_, cell)| {
                cell.path.len() == 4
                    && cell.path[0] == "document_field"
                    && cell.path[1] == "region"
                    && cell.path[2] == "0"
                    && cell.path[3] == "title"
            })
            .map(|(key, _)| key.clone())
            .expect("region title cell");
        let mut retracted = field;
        assert!(retracted.retract(&key, "title withdrawn"));
        assert!(FieldReport::from_field(&retracted).is_err());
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
