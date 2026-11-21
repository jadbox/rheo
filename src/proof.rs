//! Proof DAG and renderable certificates.
//!
//! A proof node is either an observed fact or a rule application. Rule nodes
//! reference their premise nodes; nodes are appended in topological order, so
//! verification is a single pass. The renderer is a tree view of the DAG.

use crate::canonical::{GroundAtom, fnv1a64};
use crate::syntax::Span;
use std::collections::BTreeMap;
use std::fmt::Write;

pub type NodeId = usize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Support {
    Fact(Span),
    Rule {
        rule: usize,
        premises: Vec<NodeId>,
        span: Span,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofNode {
    pub atom: GroundAtom,
    pub support: Support,
}

#[derive(Debug, Clone, Default)]
pub struct ProofGraph {
    pub nodes: Vec<ProofNode>,
    pub roots: BTreeMap<GroundAtom, NodeId>,
}

impl ProofGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn get(&self, id: NodeId) -> Option<&ProofNode> {
        self.nodes.get(id)
    }

    pub fn root(&self, atom: &GroundAtom) -> Option<NodeId> {
        self.roots.get(atom).copied()
    }

    /// Add an observed fact. If the atom already has a root, return it.
    pub fn add_fact(&mut self, atom: GroundAtom, span: Span) -> NodeId {
        if let Some(&id) = self.roots.get(&atom) {
            return id;
        }
        let id = self.nodes.len();
        self.nodes.push(ProofNode {
            atom: atom.clone(),
            support: Support::Fact(span),
        });
        self.roots.insert(atom, id);
        id
    }

    /// Add a rule application. If the atom already has a root, return it.
    /// Premises must already exist and have smaller ids.
    pub fn add_rule(
        &mut self,
        atom: GroundAtom,
        rule: usize,
        premises: Vec<NodeId>,
        span: Span,
    ) -> NodeId {
        if let Some(&id) = self.roots.get(&atom) {
            return id;
        }
        let id = self.nodes.len();
        self.nodes.push(ProofNode {
            atom: atom.clone(),
            support: Support::Rule {
                rule,
                premises,
                span,
            },
        });
        self.roots.insert(atom, id);
        id
    }

    /// Render one proof as an indented tree.
    pub fn render(&self, id: NodeId) -> String {
        let mut out = String::new();
        let mut path = Vec::new();
        self.render_into(id, 0, &mut path, &mut out);
        out
    }

    fn render_into(&self, id: NodeId, depth: usize, path: &mut Vec<NodeId>, out: &mut String) {
        let Some(node) = self.nodes.get(id) else {
            let _ = writeln!(out, "  [missing proof node {id}]");
            return;
        };
        let indent = "  ".repeat(depth);
        match &node.support {
            Support::Fact(span) => {
                let _ = writeln!(out, "{indent}{}  [observed {span}]", node.atom.key());
            }
            Support::Rule {
                rule,
                premises,
                span,
            } => {
                let _ = writeln!(
                    out,
                    "{indent}{}  [inferred by rule #{rule} {span}]",
                    node.atom.key()
                );
                if path.contains(&id) {
                    let _ = writeln!(out, "{indent}  ...");
                    return;
                }
                path.push(id);
                for &premise in premises {
                    self.render_into(premise, depth + 1, path, out);
                }
                path.pop();
            }
        }
    }

    /// Structural verification: every premise exists, every edge points
    /// backwards (acyclic), and every root names its own atom.
    pub fn verify(&self) -> Result<(), String> {
        for (id, node) in self.nodes.iter().enumerate() {
            if let Support::Rule { premises, .. } = &node.support {
                for &premise in premises {
                    if premise >= self.nodes.len() {
                        return Err(format!("node {id} references missing premise {premise}"));
                    }
                    if premise >= id {
                        return Err(format!("node {id} has a non-topological premise {premise}"));
                    }
                }
            }
        }
        for (atom, &id) in &self.roots {
            let Some(node) = self.nodes.get(id) else {
                return Err(format!(
                    "root `{}` references missing node {id}",
                    atom.key()
                ));
            };
            if &node.atom != atom {
                return Err(format!(
                    "root `{}` points at `{}`",
                    atom.key(),
                    node.atom.key()
                ));
            }
        }
        Ok(())
    }

    /// Stable hash over the proof DAG.
    pub fn proof_hash(&self) -> u64 {
        let mut bytes = Vec::new();
        for node in &self.nodes {
            bytes.extend_from_slice(node.atom.key().as_bytes());
            match &node.support {
                Support::Fact(span) => {
                    bytes.push(b'F');
                    bytes.extend_from_slice(span.source.as_bytes());
                }
                Support::Rule {
                    rule,
                    premises,
                    span,
                } => {
                    bytes.push(b'R');
                    bytes.extend_from_slice(&rule.to_le_bytes());
                    for premise in premises {
                        bytes.extend_from_slice(&premise.to_le_bytes());
                    }
                    bytes.extend_from_slice(span.source.as_bytes());
                }
            }
            bytes.push(0);
        }
        fnv1a64(&bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atom(name: &str) -> GroundAtom {
        GroundAtom::new(name, vec!["bob".to_string()])
    }

    #[test]
    fn proof_dag_renders_and_verifies() {
        let mut graph = ProofGraph::new();
        let fact = graph.add_fact(atom("p"), Span::new("a"));
        let derived = graph.add_rule(atom("q"), 0, vec![fact], Span::new("r"));
        assert!(graph.verify().is_ok());
        let text = graph.render(derived);
        assert!(text.contains("q(bob)"));
        assert!(text.contains("p(bob)"));
        assert!(text.contains("observed"));
    }

    #[test]
    fn missing_premise_is_refused() {
        let mut graph = ProofGraph::new();
        graph.add_rule(atom("q"), 0, vec![99], Span::new("r"));
        assert!(graph.verify().is_err());
    }
}
