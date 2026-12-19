//! One order of orders over every distinction IR.
//!
//! Bohm & Hiley (*The Undivided Universe* §15.6) define order as similar
//! differences and different similarities of those differences; an order of
//! orders is the structure formed at their points of contact. This module is
//! that one law.
//!
//! Every distinction IR lowers to the same concrete [`DistinctionGrid`]: a
//! rooted, prefix-closed tree of `path -> label`, where a `contact` entry is a
//! point of contact that can join two distinctions. A form's slots, effects,
//! requirements and obligations; a `CoreIR` term's rooted structure; and a
//! Horn rule's shape and positions all project to this one grid. The adapters
//! (`FormSpec`, `CoreIR`, `Rule`) are thin: they supply an n-ary join and the
//! exact unfold back to their own IR.
//!
//! The shared law is:
//!
//! 1. **Enfold.** A non-vacuous n-ary join of a set whose grids share a
//!    contact atom, verified by unfolding every member to its original key.
//! 2. **Select.** The highest connector is the maximal-coverage verified join.
//!    Every maximal connecting subset is the support of some contact atom, so
//!    the maximal supports are computed exactly. One is [`Highest::Found`],
//!    several incomparable ones are [`Highest::Frontier`], none is a named
//!    [`Refusal`]. Members a connector does not cover are named in
//!    [`Enfolded::uncovered`], never silently dropped.
//! 3. **Structure.** [`build_lattice`] folds every contact support into the
//!    global order: leaves, connectors, cover edges, levels (an order of
//!    orders), and one digest.
//!
//! "Highest" is maximal coverage by a non-vacuous connector, not the most
//! general form: the empty form would connect everything and say nothing.
//! A forced single answer over incomparable maxima is refused as a frontier.

use crate::canonical::fnv1a64;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

/// Members beyond this bound refuse rather than explode the order search.
pub const MAX_ORDER_MEMBERS: usize = 32;

/// A refusal names at most this many distinguishing atoms.
pub const MAX_DISTINGUISHING_ATOMS: usize = 48;

/// A rooted path of distinction segments from the root. The empty path is the
/// root; every other path has a parent path present in the grid.
pub type DistinctionPath = Vec<String>;

/// One entry in a distinction grid: its label and whether it is a point of
/// contact (an atom that can join distinctions) or only structure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DistinctionLabel {
    pub value: String,
    pub contact: bool,
}

/// One concrete distinction IR shared by forms, terms and rules.
///
/// The grid is a rooted tree. `common` keeps an entry only when its parent is
/// also common and every grid carries the same label, so a shared child always
/// implies the shared structure that reaches it. `atoms` returns chain-keyed
/// contact atoms, so sharing an atom is a sound point of contact.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DistinctionGrid {
    pub entries: BTreeMap<DistinctionPath, DistinctionLabel>,
}

impl DistinctionGrid {
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert an entry at a static path (segments borrowed from `&str`).
    pub fn insert(&mut self, path: &[&str], value: impl Into<String>, contact: bool) {
        let path: DistinctionPath = path.iter().map(|segment| (*segment).to_string()).collect();
        self.insert_owned(path, value, contact);
    }

    /// Insert an entry at an owned path.
    pub fn insert_owned(&mut self, path: DistinctionPath, value: impl Into<String>, contact: bool) {
        self.entries.insert(
            path,
            DistinctionLabel {
                value: value.into(),
                contact,
            },
        );
    }

    /// True when the grid has a root entry.
    pub fn is_rooted(&self) -> bool {
        self.entries.contains_key(&Vec::new())
    }

    /// Every non-root entry has its parent present.
    pub fn is_prefix_closed(&self) -> bool {
        self.entries
            .keys()
            .all(|path| path.is_empty() || self.entries.contains_key(&path[..path.len() - 1]))
    }

    /// The chain-keyed atom of one path: every segment label from the root to
    /// this path, so two grids share an atom only when the whole chain agrees.
    pub fn atom(&self, path: &[String]) -> Option<String> {
        let mut chain = String::new();
        for end in 0..=path.len() {
            let prefix = &path[..end];
            let label = self.entries.get(prefix)?;
            let segment = if end == 0 {
                "$"
            } else {
                path[end - 1].as_str()
            };
            chain.push_str(segment);
            chain.push('=');
            chain.push_str(&label.value);
            chain.push(';');
        }
        Some(chain)
    }

    /// The contact atoms of this grid. A non-contact entry is structure only.
    pub fn atoms(&self) -> BTreeSet<String> {
        self.entries
            .iter()
            .filter(|(_, label)| label.contact)
            .filter_map(|(path, _)| self.atom(path))
            .collect()
    }

    /// Stable digest of the grid's entries.
    pub fn digest(&self) -> String {
        let payload = format!("{:?}", self.entries);
        format!("grid_{:016x}", fnv1a64(payload.as_bytes()))
    }

    /// The largest prefix-closed grid common to every input.
    pub fn common(grids: &[&DistinctionGrid]) -> DistinctionGrid {
        let Some((first, rest)) = grids.split_first() else {
            return DistinctionGrid::default();
        };
        let mut common = DistinctionGrid::new();
        // `BTreeMap<Vec<String>, _>` visits a path before its children.
        for (path, label) in &first.entries {
            let parent_present =
                path.is_empty() || common.entries.contains_key(&path[..path.len() - 1]);
            if !parent_present {
                continue;
            }
            if rest
                .iter()
                .all(|grid| grid.entries.get(path) == Some(label))
            {
                common.entries.insert(path.clone(), label.clone());
            }
        }
        common
    }

    /// Every contact atom of every input that is not common to all of them.
    pub fn distinguishing(grids: &[&DistinctionGrid]) -> Vec<String> {
        let common = Self::common(grids);
        let common_atoms = common.atoms();
        let all: BTreeSet<String> = grids.iter().flat_map(|grid| grid.atoms()).collect();
        all.into_iter()
            .filter(|atom| !common_atoms.contains(atom))
            .take(MAX_DISTINGUISHING_ATOMS)
            .collect()
    }
}

/// One distinction IR as the order law sees it.
///
/// `grid` must be rooted, prefix-closed, and sound: members share a contact
/// atom only when the n-ary join is non-vacuous. A spurious atom yields a
/// named `NotConnected` refusal rather than a false form.
pub trait Distinction: Sized + Clone + Debug {
    /// The connector: a form of forms, a generalized term, or a generalized
    /// rule.
    type Form: Clone + Debug;
    /// Alpha-invariant identity of one member.
    type Key: Ord + Clone + Debug;

    fn key(&self) -> Self::Key;

    /// Lower this distinction to the one shared distinction grid.
    fn grid(&self) -> DistinctionGrid;

    /// The grid of a connector's own common core.
    fn form_grid(form: &Self::Form) -> DistinctionGrid;

    /// Least general non-vacuous n-ary join, or `None` when the members share
    /// no point of contact or no common shape.
    fn enfold(members: &[Self]) -> Option<Self::Form>;

    /// Reconstruct one member from a connector by its identity key.
    fn unfold(form: &Self::Form, member: &Self) -> Option<Self>;

    /// True when the connector erased every distinction.
    fn is_vacuous(form: &Self::Form) -> bool;

    /// Number of explicit difference variables in the connector.
    fn differences(form: &Self::Form) -> usize;

    /// A named conflict that makes the join unusable (for example a
    /// contradictory scope). The default is no conflict.
    fn conflict(form: &Self::Form) -> Option<String> {
        let _ = form;
        None
    }

    /// True when the connector exceeded the order's explicit level cap.
    fn fuel(form: &Self::Form) -> Option<(usize, usize)> {
        let _ = form;
        None
    }
}

/// A verified connector and the members it reconstructs.
#[derive(Clone, Debug)]
pub struct Enfolded<D: Distinction>
where
    D::Form: Clone + Debug,
    D::Key: Clone + Debug,
{
    pub form: D::Form,
    /// The requested members this connector covers.
    pub members: Vec<D::Key>,
    /// Requested members it does not cover: the named gap of a limited mirror.
    pub uncovered: Vec<D::Key>,
}

impl<D: Distinction> Enfolded<D> {
    /// The explicit differences that keep this connector from erasing its
    /// members.
    pub fn differences(&self) -> usize {
        D::differences(&self.form)
    }
}

/// Why no connecting form was returned.
#[derive(Clone, Debug)]
pub enum Refusal<D: Distinction>
where
    D::Key: Clone + Debug,
{
    /// Fewer than two distinct members: there is nothing to connect.
    TooFew { members: usize },
    /// More members than the order search admits.
    TooMany { members: usize, cap: usize },
    /// No point of contact is shared by two members.
    NoCommonForm {
        members: Vec<D::Key>,
        distinguishing: Vec<String>,
    },
    /// A shared atom did not yield a join: the adapter's grid is unsound.
    NotConnected { members: Vec<D::Key> },
    /// The join exists but is unusable because of a named conflict.
    Conflict {
        members: Vec<D::Key>,
        reason: String,
    },
    /// The join exceeded the explicit order level cap.
    FuelExhausted { level: usize, cap: usize },
    /// A member grid was not rooted or not prefix-closed.
    MalformedGrid {
        member: D::Key,
        reason: &'static str,
    },
    /// A connector failed to reconstruct a member with its original key.
    Lossy { member: D::Key },
}

/// The result of looking for the highest connecting form.
#[derive(Clone, Debug)]
pub enum Highest<D: Distinction>
where
    D::Form: Clone + Debug,
    D::Key: Clone + Debug,
{
    /// One maximal connector, verified against the members it covers.
    Found(Enfolded<D>),
    /// Incomparable maximal connectors; none dominates the others.
    Frontier(Vec<Enfolded<D>>),
    /// No connector, with the named cause.
    Refused(Refusal<D>),
}

/// One node of the global order lattice: a leaf distinction or a verified
/// connector over a contact support.
#[derive(Clone, Debug)]
pub struct LatticeNode<D: Distinction>
where
    D::Form: Clone + Debug,
    D::Key: Clone + Debug,
{
    pub id: String,
    /// 0 for a leaf; a connector's level is one above its deepest child, so a
    /// connector of connectors is an order of orders.
    pub level: usize,
    /// The members this node covers (one for a leaf).
    pub members: Vec<D::Key>,
    /// The contact atoms of the connector's common core (the leaf's own atoms
    /// for a leaf).
    pub common_atoms: Vec<String>,
    /// `None` for a leaf.
    pub connector: Option<D::Form>,
    pub differences: usize,
}

/// A cover relation in the order lattice: `general` covers `specific`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LatticeEdge {
    pub general: String,
    pub specific: String,
}

/// The global order over a finite set of distinctions, built from every
/// point of contact. One digest covers the nodes and edges; no second store.
#[derive(Clone, Debug)]
pub struct OrderLattice<D: Distinction>
where
    D::Form: Clone + Debug,
    D::Key: Clone + Debug,
{
    pub nodes: Vec<LatticeNode<D>>,
    pub edges: Vec<LatticeEdge>,
    pub refusals: Vec<Refusal<D>>,
}

impl<D: Distinction> OrderLattice<D> {
    /// Stable digest of the lattice structure.
    pub fn digest(&self) -> String {
        let mut payload = String::new();
        for node in &self.nodes {
            payload.push_str(&format!(
                "node:{}:{}:{:?}:{:?}:{};",
                node.id, node.level, node.members, node.common_atoms, node.differences
            ));
        }
        for edge in &self.edges {
            payload.push_str(&format!("edge:{}>{};", edge.general, edge.specific));
        }
        format!("order_{:016x}", fnv1a64(payload.as_bytes()))
    }

    /// The tallest level: how many orders of orders the lattice reaches. A
    /// lattice with no connector has height 0.
    pub fn height(&self) -> usize {
        self.nodes.iter().map(|node| node.level).max().unwrap_or(0)
    }

    /// Nodes with nothing more general above them.
    pub fn maximal_nodes(&self) -> Vec<&LatticeNode<D>> {
        self.nodes
            .iter()
            .filter(|node| {
                node.connector.is_some() && !self.edges.iter().any(|edge| edge.specific == node.id)
            })
            .collect()
    }
}

fn node_id<K: Debug>(prefix: &str, members: &[K]) -> String {
    let mut payload = String::new();
    for member in members {
        payload.push_str(&format!("{member:?}\n"));
    }
    format!("{prefix}_{:016x}", fnv1a64(payload.as_bytes()))
}

/// The outcome of trying to build the n-ary connector for a set of members.
enum JoinOutcome<D: Distinction>
where
    D::Form: Clone + Debug,
    D::Key: Clone + Debug,
{
    Connected(Enfolded<D>),
    NoCommon,
    Conflict(String),
    Fuel(usize, usize),
    Lossy(D::Key),
}

/// Build the n-ary connector for `members`, verify every reconstruction, and
/// name the first member that fails.
fn connect<D: Distinction>(members: &[D], requested: &[D::Key]) -> JoinOutcome<D> {
    let Some(form) = D::enfold(members) else {
        return JoinOutcome::NoCommon;
    };
    if D::is_vacuous(&form) {
        return JoinOutcome::NoCommon;
    }
    if let Some(reason) = D::conflict(&form) {
        return JoinOutcome::Conflict(reason);
    }
    if let Some((level, cap)) = D::fuel(&form) {
        return JoinOutcome::Fuel(level, cap);
    }
    for member in members {
        match D::unfold(&form, member) {
            Some(rebuilt) if D::key(&rebuilt) == D::key(member) => {}
            _ => return JoinOutcome::Lossy(D::key(member)),
        }
    }
    let member_keys: Vec<D::Key> = members.iter().map(D::key).collect();
    let uncovered: Vec<D::Key> = requested
        .iter()
        .filter(|key| !member_keys.contains(key))
        .cloned()
        .collect();
    JoinOutcome::Connected(Enfolded {
        form,
        members: member_keys,
        uncovered,
    })
}

/// Deduplicate and sort members by identity key.
fn unique_members<D: Distinction>(members: &[D]) -> Vec<D> {
    let mut unique: Vec<D> = Vec::new();
    let mut seen: BTreeSet<D::Key> = BTreeSet::new();
    for member in members {
        if seen.insert(D::key(member)) {
            unique.push(member.clone());
        }
    }
    unique.sort_by(|left, right| D::key(left).cmp(&D::key(right)));
    unique
}

/// The maximal contact supports over a set of grids: deduplicated, size at
/// least two, and not contained in another support.
fn maximal_supports<D: Distinction>(unique: &[D]) -> Vec<Vec<usize>> {
    let atom_sets: Vec<BTreeSet<String>> =
        unique.iter().map(|member| member.grid().atoms()).collect();
    let mut supports: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (index, atoms) in atom_sets.iter().enumerate() {
        for atom in atoms {
            supports.entry(atom.clone()).or_default().push(index);
        }
    }
    let mut best: Vec<Vec<usize>> = supports
        .values()
        .filter(|support| support.len() >= 2)
        .cloned()
        .collect();
    best.sort();
    best.dedup();
    let sets: Vec<BTreeSet<usize>> = best
        .iter()
        .map(|support| support.iter().copied().collect())
        .collect();
    best.iter()
        .enumerate()
        .filter(|(index, _)| {
            !sets.iter().enumerate().any(|(other_index, other)| {
                other_index != *index && sets[*index].is_subset(other) && sets[*index] != *other
            })
        })
        .map(|(_, support)| support.clone())
        .collect()
}

fn malformed_grid<D: Distinction>(member: &D) -> Option<Refusal<D>> {
    let grid = member.grid();
    if !grid.is_rooted() {
        return Some(Refusal::MalformedGrid {
            member: D::key(member),
            reason: "grid is not rooted",
        });
    }
    if !grid.is_prefix_closed() {
        return Some(Refusal::MalformedGrid {
            member: D::key(member),
            reason: "grid is not prefix-closed",
        });
    }
    None
}

/// The highest connecting form for a set of distinctions.
pub fn highest<D: Distinction>(members: &[D]) -> Highest<D> {
    let unique = unique_members(members);
    let requested: Vec<D::Key> = unique.iter().map(D::key).collect();
    if unique.len() < 2 {
        return Highest::Refused(Refusal::TooFew {
            members: unique.len(),
        });
    }
    if unique.len() > MAX_ORDER_MEMBERS {
        return Highest::Refused(Refusal::TooMany {
            members: unique.len(),
            cap: MAX_ORDER_MEMBERS,
        });
    }
    if let Some(refusal) = unique.iter().find_map(malformed_grid) {
        return Highest::Refused(refusal);
    }
    let maximal = maximal_supports(&unique);
    if maximal.is_empty() {
        let grids: Vec<DistinctionGrid> = unique.iter().map(D::grid).collect();
        let grid_refs: Vec<&DistinctionGrid> = grids.iter().collect();
        return Highest::Refused(Refusal::NoCommonForm {
            members: requested,
            distinguishing: DistinctionGrid::distinguishing(&grid_refs),
        });
    }
    let mut connectors = Vec::new();
    for support in &maximal {
        let group: Vec<D> = support.iter().map(|&index| unique[index].clone()).collect();
        match connect(&group, &requested) {
            JoinOutcome::Connected(connector) => connectors.push(connector),
            JoinOutcome::NoCommon => {
                return Highest::Refused(Refusal::NotConnected {
                    members: group.iter().map(D::key).collect(),
                });
            }
            JoinOutcome::Conflict(reason) => {
                return Highest::Refused(Refusal::Conflict {
                    members: group.iter().map(D::key).collect(),
                    reason,
                });
            }
            JoinOutcome::Fuel(level, cap) => {
                return Highest::Refused(Refusal::FuelExhausted { level, cap });
            }
            JoinOutcome::Lossy(member) => return Highest::Refused(Refusal::Lossy { member }),
        }
    }
    if connectors.len() == 1 {
        Highest::Found(connectors.remove(0))
    } else {
        Highest::Frontier(connectors)
    }
}

/// Build the global order: one leaf per distinction, one connector per
/// non-vacuous contact support, cover edges, and levels. Every node is
/// verified; a failed join is a named refusal, never a silent omission.
pub fn build_lattice<D: Distinction>(members: &[D]) -> OrderLattice<D> {
    let unique = unique_members(members);
    let mut nodes: Vec<LatticeNode<D>> = Vec::new();
    let mut supports: Vec<BTreeSet<D::Key>> = Vec::new();
    let mut refusals = Vec::new();
    let mut valid: Vec<D> = Vec::new();
    for member in unique {
        match malformed_grid(&member) {
            Some(refusal) => refusals.push(refusal),
            None => valid.push(member),
        }
    }
    let unique = valid;
    let requested: Vec<D::Key> = unique.iter().map(D::key).collect();

    for member in &unique {
        let key = D::key(member);
        let grid = member.grid();
        nodes.push(LatticeNode {
            id: node_id("member", std::slice::from_ref(&key)),
            level: 0,
            members: vec![key.clone()],
            common_atoms: grid.atoms().into_iter().collect(),
            connector: None,
            differences: 0,
        });
        supports.push([key].into_iter().collect());
    }

    let atom_sets: Vec<BTreeSet<String>> =
        unique.iter().map(|member| member.grid().atoms()).collect();
    let mut by_atom: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (index, atoms) in atom_sets.iter().enumerate() {
        for atom in atoms {
            by_atom.entry(atom.clone()).or_default().push(index);
        }
    }
    let mut contact_supports: Vec<Vec<usize>> = by_atom
        .values()
        .filter(|support| support.len() >= 2)
        .cloned()
        .collect();
    contact_supports.sort();
    contact_supports.dedup();

    for support in contact_supports {
        let group: Vec<D> = support.iter().map(|&index| unique[index].clone()).collect();
        let member_keys: Vec<D::Key> = group.iter().map(D::key).collect();
        match connect(&group, &requested) {
            JoinOutcome::Connected(connector) => {
                let grid = D::form_grid(&connector.form);
                supports.push(member_keys.iter().cloned().collect());
                nodes.push(LatticeNode {
                    id: node_id("order", &member_keys),
                    level: 0,
                    members: member_keys,
                    common_atoms: grid.atoms().into_iter().collect(),
                    differences: connector.differences(),
                    connector: Some(connector.form),
                });
            }
            JoinOutcome::NoCommon => refusals.push(Refusal::NotConnected {
                members: member_keys,
            }),
            JoinOutcome::Conflict(reason) => refusals.push(Refusal::Conflict {
                members: member_keys,
                reason,
            }),
            JoinOutcome::Fuel(level, cap) => refusals.push(Refusal::FuelExhausted { level, cap }),
            JoinOutcome::Lossy(member) => refusals.push(Refusal::Lossy { member }),
        }
    }

    // Cover edges: `general` strictly contains `specific` with no intermediate
    // node. Both endpoints are nodes; leaves are singleton supports. The
    // strict-containment matrix is computed once so the triple test is cheap.
    let strict: Vec<Vec<bool>> = supports
        .iter()
        .map(|general| {
            supports
                .iter()
                .map(|specific| specific.len() < general.len() && specific.is_subset(general))
                .collect()
        })
        .collect();
    let mut edges = Vec::new();
    for general in 0..supports.len() {
        for specific in 0..supports.len() {
            if !strict[general][specific] {
                continue;
            }
            let covered = (0..supports.len())
                .any(|middle| strict[middle][specific] && strict[general][middle]);
            if !covered {
                edges.push(LatticeEdge {
                    general: nodes[general].id.clone(),
                    specific: nodes[specific].id.clone(),
                });
            }
        }
    }
    edges.sort();
    edges.dedup();

    // Levels: a connector sits one above its deepest covered node. Supports
    // are computed in increasing size, so children are resolved first.
    let mut order: Vec<usize> = (0..nodes.len()).collect();
    order.sort_by_key(|&index| (supports[index].len(), index));
    for index in order {
        if nodes[index].connector.is_none() {
            continue;
        }
        let deepest = edges
            .iter()
            .filter(|edge| edge.general == nodes[index].id)
            .filter_map(|edge| nodes.iter().find(|node| node.id == edge.specific))
            .map(|node| node.level)
            .max()
            .unwrap_or(0);
        nodes[index].level = deepest + 1;
    }

    OrderLattice {
        nodes,
        edges,
        refusals,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct SetMember {
        name: String,
        atoms: Vec<String>,
    }

    impl SetMember {
        fn new(name: &str, atoms: &[&str]) -> Self {
            Self {
                name: name.to_string(),
                atoms: atoms.iter().map(|atom| (*atom).to_string()).collect(),
            }
        }
    }

    #[derive(Clone, Debug)]
    struct SetForm {
        common: BTreeSet<String>,
        parents: Vec<(String, BTreeSet<String>)>,
    }

    impl Distinction for SetMember {
        type Form = SetForm;
        type Key = String;

        fn key(&self) -> String {
            self.name.clone()
        }

        fn grid(&self) -> DistinctionGrid {
            let mut grid = DistinctionGrid::new();
            grid.insert(&[], "set", false);
            grid.insert(&["atom"], "group", false);
            for atom in &self.atoms {
                grid.insert(&["atom", atom.as_str()], "present", true);
            }
            grid
        }

        fn form_grid(form: &SetForm) -> DistinctionGrid {
            let mut grid = DistinctionGrid::new();
            grid.insert(&[], "set", false);
            grid.insert(&["atom"], "group", false);
            for atom in &form.common {
                grid.insert(&["atom", atom.as_str()], "present", true);
            }
            grid
        }

        fn enfold(members: &[SetMember]) -> Option<SetForm> {
            let first = members.first()?;
            let common: BTreeSet<String> = members.iter().skip(1).fold(
                first.atoms.iter().cloned().collect(),
                |common, member| {
                    let next: BTreeSet<String> = member.atoms.iter().cloned().collect();
                    common.intersection(&next).cloned().collect()
                },
            );
            if common.is_empty() {
                return None;
            }
            Some(SetForm {
                common,
                parents: members
                    .iter()
                    .map(|member| (member.name.clone(), member.atoms.iter().cloned().collect()))
                    .collect(),
            })
        }

        fn unfold(form: &SetForm, member: &SetMember) -> Option<SetMember> {
            form.parents
                .iter()
                .find(|(name, _)| name == &member.name)
                .map(|(name, atoms)| SetMember {
                    name: name.clone(),
                    atoms: atoms.iter().cloned().collect(),
                })
        }

        fn is_vacuous(form: &SetForm) -> bool {
            form.common.is_empty()
        }

        fn differences(form: &SetForm) -> usize {
            form.parents.len()
        }
    }

    #[test]
    fn a_shared_point_of_contact_is_one_highest_form() {
        let members = vec![
            SetMember::new("a", &["loop", "render"]),
            SetMember::new("b", &["loop", "state"]),
            SetMember::new("c", &["loop", "input"]),
        ];
        match highest(&members) {
            Highest::Found(found) => {
                assert_eq!(found.members, vec!["a", "b", "c"]);
                assert!(found.uncovered.is_empty());
                assert!(found.form.common.contains("loop"));
                for member in &members {
                    assert_eq!(
                        SetMember::unfold(&found.form, member).map(|m| m.grid()),
                        Some(member.grid()),
                        "each member unfolds to the same distinction grid"
                    );
                }
            }
            other => panic!("expected one connector, got {other:?}"),
        }
    }

    #[test]
    fn disjoint_pairs_are_a_frontier_not_a_forced_answer() {
        let members = vec![
            SetMember::new("a", &["x", "y"]),
            SetMember::new("b", &["x", "z"]),
            SetMember::new("c", &["y", "z"]),
        ];
        match highest(&members) {
            Highest::Frontier(frontier) => {
                assert_eq!(frontier.len(), 3);
                let covered: Vec<&Vec<String>> = frontier.iter().map(|f| &f.members).collect();
                assert!(covered.contains(&&vec!["a".to_string(), "b".to_string()]));
                assert!(covered.contains(&&vec!["a".to_string(), "c".to_string()]));
                assert!(covered.contains(&&vec!["b".to_string(), "c".to_string()]));
            }
            other => panic!("expected a frontier, got {other:?}"),
        }
    }

    #[test]
    fn a_container_support_dominates_its_pairs_and_names_the_gap() {
        let members = vec![
            SetMember::new("a", &["loop", "x"]),
            SetMember::new("b", &["loop", "x"]),
            SetMember::new("c", &["loop"]),
            SetMember::new("d", &["render"]),
        ];
        match highest(&members) {
            Highest::Found(found) => {
                assert_eq!(found.members, vec!["a", "b", "c"]);
                assert_eq!(found.uncovered, vec!["d"]);
            }
            other => panic!("expected the larger support, got {other:?}"),
        }
    }

    #[test]
    fn no_shared_atom_is_a_named_refusal() {
        let members = vec![
            SetMember::new("a", &["only_a"]),
            SetMember::new("b", &["only_b"]),
        ];
        match highest(&members) {
            Highest::Refused(Refusal::NoCommonForm {
                members,
                distinguishing,
            }) => {
                assert_eq!(members, vec!["a", "b"]);
                assert!(distinguishing.iter().any(|atom| atom.contains("only_a")));
                assert!(distinguishing.iter().any(|atom| atom.contains("only_b")));
            }
            other => panic!("expected a named refusal, got {other:?}"),
        }
    }

    #[test]
    fn one_member_and_duplicates_are_decided() {
        let single = vec![SetMember::new("a", &["x"])];
        assert!(matches!(
            highest(&single),
            Highest::Refused(Refusal::TooFew { members: 1 })
        ));
        let duplicates = vec![SetMember::new("a", &["x"]), SetMember::new("a", &["x"])];
        assert!(matches!(
            highest(&duplicates),
            Highest::Refused(Refusal::TooFew { members: 1 })
        ));
    }

    #[derive(Clone, Debug)]
    struct LossyMember(&'static str);

    #[derive(Clone, Debug)]
    struct LossyForm;

    impl Distinction for LossyMember {
        type Form = LossyForm;
        type Key = String;

        fn key(&self) -> String {
            self.0.to_string()
        }

        fn grid(&self) -> DistinctionGrid {
            let mut grid = DistinctionGrid::new();
            grid.insert(&[], "lossy", false);
            grid.insert(&["x"], "present", true);
            grid
        }

        fn form_grid(_form: &LossyForm) -> DistinctionGrid {
            let mut grid = DistinctionGrid::new();
            grid.insert(&[], "lossy", false);
            grid.insert(&["x"], "present", true);
            grid
        }

        fn enfold(_members: &[LossyMember]) -> Option<LossyForm> {
            Some(LossyForm)
        }

        fn unfold(_form: &LossyForm, _member: &LossyMember) -> Option<LossyMember> {
            None
        }

        fn is_vacuous(_form: &LossyForm) -> bool {
            false
        }

        fn differences(_form: &LossyForm) -> usize {
            0
        }
    }

    #[test]
    fn a_lossy_reconstruction_refuses_by_member() {
        let members = vec![LossyMember("a"), LossyMember("b")];
        match highest(&members) {
            Highest::Refused(Refusal::Lossy { member }) => assert_eq!(member, "a"),
            other => panic!("expected a lossy refusal, got {other:?}"),
        }
    }

    #[test]
    fn a_grid_is_rooted_prefix_closed_and_chain_keyed() {
        let grid = SetMember::new("a", &["x"]).grid();
        assert!(grid.is_rooted());
        assert!(grid.is_prefix_closed());
        assert!(grid.atoms().iter().any(|atom| atom.contains("x=present;")));
        let mut broken = DistinctionGrid::new();
        broken.insert(&["child"], "value", true);
        assert!(!broken.is_prefix_closed());
    }

    #[test]
    fn the_lattice_is_an_order_of_orders_with_cover_edges() {
        let members = vec![
            SetMember::new("a", &["loop", "x"]),
            SetMember::new("b", &["loop", "x"]),
            SetMember::new("c", &["loop"]),
        ];
        let lattice = build_lattice(&members);
        assert!(lattice.refusals.is_empty());
        // 3 leaves + the pair connector {a,b} + the triple connector {a,b,c}.
        assert_eq!(lattice.nodes.len(), 5);
        assert_eq!(lattice.height(), 2, "the triple connector orders the pair");
        let top = lattice.maximal_nodes();
        assert_eq!(top.len(), 1);
        assert_eq!(top[0].members.len(), 3);
        assert_eq!(top[0].level, 2);
        assert!(lattice.edges.iter().any(|edge| edge.general == top[0].id));
        assert_eq!(
            lattice.digest(),
            build_lattice(&members).digest(),
            "the lattice digest is deterministic"
        );
    }

    #[derive(Clone, Debug)]
    struct MalformedMember(&'static str);

    impl Distinction for MalformedMember {
        type Form = ();
        type Key = String;

        fn key(&self) -> String {
            self.0.to_string()
        }

        fn grid(&self) -> DistinctionGrid {
            let mut grid = DistinctionGrid::new();
            grid.insert(&[], "malformed", false);
            grid.insert(&["missing-parent", "child"], "present", true);
            grid
        }

        fn form_grid(_form: &()) -> DistinctionGrid {
            DistinctionGrid::new()
        }

        fn enfold(_members: &[MalformedMember]) -> Option<()> {
            Some(())
        }

        fn unfold(_form: &(), _member: &MalformedMember) -> Option<MalformedMember> {
            None
        }

        fn is_vacuous(_form: &()) -> bool {
            true
        }

        fn differences(_form: &()) -> usize {
            0
        }
    }

    #[test]
    fn a_malformed_grid_refuses_by_member_and_reason() {
        let members = vec![MalformedMember("a"), MalformedMember("b")];
        match highest(&members) {
            Highest::Refused(Refusal::MalformedGrid { member, reason }) => {
                assert_eq!(member, "a");
                assert!(reason.contains("prefix-closed"));
            }
            other => panic!("expected a malformed-grid refusal, got {other:?}"),
        }
        let lattice = build_lattice(&members);
        assert_eq!(lattice.refusals.len(), 2);
        assert!(lattice.nodes.is_empty());
    }
}
