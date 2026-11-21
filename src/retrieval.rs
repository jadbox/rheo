//! Retrieval controls for R4.1.
//!
//! BM25 over clause text and BFS over the term co-occurrence graph are
//! **controls**, not truth. They propose facts; the caller still checks the
//! query by unification. The materialized table remains the authority.

use crate::canonical::GroundAtom;
use crate::reason::Knowledge;
use crate::syntax::{Atom, Term};
use rheo_algebra::Adjacency;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// BM25 over predicate/argument tokens.
#[derive(Debug, Clone)]
pub struct Bm25Index {
    facts: Vec<GroundAtom>,
    postings: BTreeMap<String, Vec<(usize, usize)>>,
    lengths: Vec<usize>,
    average_length: f64,
}

impl Bm25Index {
    pub fn build(knowledge: &Knowledge) -> Self {
        let facts: Vec<GroundAtom> = knowledge
            .complex
            .iter()
            .map(|(atom, _)| atom.clone())
            .collect();
        let mut postings: BTreeMap<String, Vec<(usize, usize)>> = BTreeMap::new();
        let mut lengths = Vec::with_capacity(facts.len());
        for (doc, atom) in facts.iter().enumerate() {
            let terms = document_terms(atom);
            lengths.push(terms.len());
            let mut frequencies: BTreeMap<&str, usize> = BTreeMap::new();
            for term in &terms {
                *frequencies.entry(term.as_str()).or_default() += 1;
            }
            for (term, frequency) in frequencies {
                postings
                    .entry(term.to_string())
                    .or_default()
                    .push((doc, frequency));
            }
        }
        let total: usize = lengths.iter().sum();
        let average_length = if facts.is_empty() {
            0.0
        } else {
            total as f64 / facts.len() as f64
        };
        Self {
            facts,
            postings,
            lengths,
            average_length,
        }
    }

    pub fn len(&self) -> usize {
        self.facts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.facts.is_empty()
    }

    /// Top-k facts by BM25 against the query's predicate/constants.
    pub fn search(&self, query: &Atom, top_k: usize) -> Vec<GroundAtom> {
        if top_k == 0 || self.facts.is_empty() {
            return Vec::new();
        }
        let tokens = query_terms(query);
        if tokens.is_empty() {
            return Vec::new();
        }
        let total_docs = self.facts.len() as f64;
        let k1 = 1.2;
        let b = 0.75;
        let mut scores: BTreeMap<usize, f64> = BTreeMap::new();
        for token in tokens {
            let Some(postings) = self.postings.get(&token) else {
                continue;
            };
            let df = postings.len() as f64;
            let idf = (1.0 + (total_docs - df + 0.5) / (df + 0.5)).ln();
            for &(doc, tf) in postings {
                let tf = tf as f64;
                let length = self.lengths[doc] as f64;
                let denominator = tf + k1 * (1.0 - b + b * length / self.average_length.max(1.0));
                *scores.entry(doc).or_default() += idf * tf * (k1 + 1.0) / denominator;
            }
        }
        let mut ranked: Vec<(usize, f64)> = scores.into_iter().collect();
        ranked.sort_by(|left, right| {
            right
                .1
                .partial_cmp(&left.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| self.facts[left.0].key().cmp(&self.facts[right.0].key()))
        });
        ranked
            .into_iter()
            .take(top_k)
            .map(|(doc, _)| self.facts[doc].clone())
            .collect()
    }
}

/// BFS over the term co-occurrence graph.
#[derive(Debug, Clone)]
pub struct BfsIndex {
    facts: Vec<GroundAtom>,
    terms: BTreeMap<String, usize>,
    graph: Adjacency,
}

impl BfsIndex {
    pub fn build(knowledge: &Knowledge) -> Result<Self, String> {
        let facts: Vec<GroundAtom> = knowledge
            .complex
            .iter()
            .map(|(atom, _)| atom.clone())
            .collect();
        let mut terms = BTreeMap::new();
        for atom in &facts {
            for arg in &atom.args {
                let next = terms.len();
                terms.entry(arg.clone()).or_insert(next);
            }
        }
        let graph = knowledge.complex.term_graph()?;
        Ok(Self {
            facts,
            terms,
            graph,
        })
    }

    pub fn len(&self) -> usize {
        self.facts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.facts.is_empty()
    }

    /// Top-k facts by term proximity to the query constants, within `depth`.
    ///
    /// A fully open query has no BFS seed and returns an empty candidate set;
    /// that is a property of the control, not a bug.
    pub fn search(&self, query: &Atom, top_k: usize, depth: usize) -> Vec<GroundAtom> {
        if top_k == 0 || self.facts.is_empty() {
            return Vec::new();
        }
        let mut distances: BTreeMap<usize, usize> = BTreeMap::new();
        let mut queue = VecDeque::new();
        for term in &query.args {
            if let Term::Const(value) = term
                && let Some(&start) = self.terms.get(value)
            {
                distances.entry(start).or_insert(0);
                queue.push_back((start, 0usize));
            }
        }
        if queue.is_empty() {
            return Vec::new();
        }
        while let Some((node, distance)) = queue.pop_front() {
            if distance >= depth {
                continue;
            }
            let Some(neighbors) = self.graph.neighbors(node) else {
                continue;
            };
            for &next in neighbors {
                if distances.contains_key(&next) {
                    continue;
                }
                distances.insert(next, distance + 1);
                queue.push_back((next, distance + 1));
            }
        }

        let mut scores: Vec<(usize, f64)> = Vec::new();
        for (index, fact) in self.facts.iter().enumerate() {
            if fact.pred != query.pred || fact.args.len() != query.args.len() {
                continue;
            }
            let mut score = 0.0;
            for arg in &fact.args {
                if let Some(&term) = self.terms.get(arg)
                    && let Some(&distance) = distances.get(&term)
                {
                    score += 1.0 / (1.0 + distance as f64);
                }
            }
            if score > 0.0 {
                scores.push((index, score));
            }
        }
        scores.sort_by(|left, right| {
            right
                .1
                .partial_cmp(&left.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| self.facts[left.0].key().cmp(&self.facts[right.0].key()))
        });
        scores
            .into_iter()
            .take(top_k)
            .map(|(index, _)| self.facts[index].clone())
            .collect()
    }
}

fn document_terms(atom: &GroundAtom) -> Vec<String> {
    let mut terms = Vec::with_capacity(1 + atom.args.len() * 2);
    terms.push(atom.pred.clone());
    for (index, arg) in atom.args.iter().enumerate() {
        terms.push(arg.clone());
        terms.push(format!("{}/{index}={arg}", atom.pred));
    }
    terms
}

fn query_terms(atom: &Atom) -> Vec<String> {
    let mut terms = BTreeSet::new();
    terms.insert(atom.pred.clone());
    for (index, term) in atom.args.iter().enumerate() {
        if let Term::Const(value) = term {
            terms.insert(value.clone());
            terms.insert(format!("{}/{index}={value}", atom.pred));
        }
    }
    terms.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reason::evaluate;
    use crate::syntax::parse_program;

    fn chain() -> (Knowledge, Atom) {
        let mut input = String::from("pred edge(agent, agent).\npred two_hop(agent, agent).\n");
        for i in 0..20 {
            input.push_str(&format!("fact @src(\"s{i}\") edge(n{i}, n{}).\n", i + 1));
        }
        input.push_str("rule @src(\"r\") two_hop(?x, ?z) :- edge(?x, ?y), edge(?y, ?z).\n");
        let knowledge = evaluate(&parse_program(&input).unwrap()).unwrap();
        let query = crate::syntax::parse_atom("two_hop(n0, ?z)").unwrap();
        (knowledge, query)
    }

    #[test]
    fn bm25_retrieves_the_exact_selective_fact() {
        let (knowledge, query) = chain();
        let index = Bm25Index::build(&knowledge);
        let candidates = index.search(&query, 5);
        assert!(
            candidates.iter().any(|fact| fact.key() == "two_hop(n0,n2)"),
            "{candidates:?}"
        );
    }

    #[test]
    fn bfs_retrieves_the_exact_selective_fact() {
        let (knowledge, query) = chain();
        let index = BfsIndex::build(&knowledge).unwrap();
        let candidates = index.search(&query, 5, 2);
        assert!(
            candidates.iter().any(|fact| fact.key() == "two_hop(n0,n2)"),
            "{candidates:?}"
        );
    }

    #[test]
    fn a_fully_open_query_has_no_bfs_seed() {
        let (knowledge, _) = chain();
        let index = BfsIndex::build(&knowledge).unwrap();
        let query = crate::syntax::parse_atom("two_hop(?x, ?z)").unwrap();
        assert!(index.search(&query, 10, 2).is_empty());
    }
}
