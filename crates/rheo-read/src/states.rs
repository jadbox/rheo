//! Canonical states and complementary antonyms, declared, never inferred.
//!
//! The reader's contradiction law needs to know which adjectives a subject can
//! hold at once. WordNet's `!` pointer conflates complementary antonyms
//! (`alive`/`dead`, `pure`/`impure`, which cannot both hold) with contrary ones
//! (`open`/`closed`, `hot`/`cold`, which succeed each other), so it cannot be
//! used for that. This lexicon states it, one line per adjective:
//!
//! ```text
//! surface \t canonical \t antonym \t kind
//! pure     \t pure       \t impure   \t complementary
//! pristine \t pure       \t          \t
//! open     \t open       \t closed   \t contrary
//! ```
//!
//! `kind` is `complementary` (cannot both hold) or `contrary` (can change);
//! anything else is refused, so a typo cannot silently disable a weed. An empty
//! lexicon is a no-op and therefore sound.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct States {
    /// Normalized surface form → canonical state.
    canonical: BTreeMap<String, String>,
    /// Canonical state → its complementary antonym, symmetric.
    complementary: BTreeMap<String, String>,
    /// Canonical state → its declared exclusive group: two states in one group
    /// cannot both hold. Unlike antonymy, a group is multi-valued.
    group: BTreeMap<String, String>,
    /// Lines accepted, for the caller to report.
    loaded: usize,
}

impl States {
    pub fn load(path: &Path) -> Result<Self, String> {
        let input =
            fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let mut states = States::default();
        for (index, raw) in input.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() < 2 {
                return Err(format!(
                    "{}:{}: expected surface, canonical",
                    path.display(),
                    index + 1
                ));
            }
            let surface = crate::index::normalize(fields[0].trim());
            let canonical = crate::index::normalize(fields[1].trim());
            if surface.is_empty() || canonical.is_empty() {
                return Err(format!(
                    "{}:{}: empty surface or canonical",
                    path.display(),
                    index + 1
                ));
            }
            states.canonical.insert(surface, canonical.clone());
            let group = fields
                .get(4)
                .map(|field| crate::index::normalize(field.trim()))
                .unwrap_or_default();
            if !group.is_empty() {
                if let Some(existing) = states.group.get(&canonical)
                    && existing != &group
                {
                    return Err(format!(
                        "{}:{}: `{canonical}` is already in exclusive group `{existing}`",
                        path.display(),
                        index + 1
                    ));
                }
                states.group.insert(canonical.clone(), group);
            }
            let antonym = fields
                .get(2)
                .map(|field| crate::index::normalize(field.trim()));
            let kind = fields.get(3).map(|field| field.trim()).unwrap_or("");
            match kind {
                "" => {}
                "complementary" => {
                    let Some(antonym) = antonym.filter(|value| !value.is_empty()) else {
                        return Err(format!(
                            "{}:{}: `complementary` needs an antonym",
                            path.display(),
                            index + 1
                        ));
                    };
                    states
                        .complementary
                        .insert(canonical.clone(), antonym.clone());
                    states.complementary.insert(antonym, canonical);
                }
                "contrary" => {}
                other => {
                    return Err(format!(
                        "{}:{}: unknown kind `{other}` (complementary or contrary)",
                        path.display(),
                        index + 1
                    ));
                }
            }
            states.loaded += 1;
        }
        Ok(states)
    }

    /// Whether the adjective is a declared state. Only declared states feed the
    /// contradiction law; every other adjective is a colour or a compound noun.
    /// Returns `true` when `canonical` contains the surface.
    pub fn declares(&self, surface: &str) -> bool {
        self.canonical
            .contains_key(&crate::index::normalize(surface))
    }

    /// The canonical form of a surface adjective, or the surface itself when
    /// the lexicon is silent.
    pub fn canonical(&self, surface: &str) -> String {
        self.canonical
            .get(&crate::index::normalize(surface))
            .cloned()
            .unwrap_or_else(|| surface.to_string())
    }

    /// Whether two adjectives are declared complementary antonyms: they cannot
    /// both hold at once.
    /// Returns `true` when `left` is not equal to `right`; `self.complementary` maps `left` to `right`.
    pub fn complementary(&self, left: &str, right: &str) -> bool {
        if left == right {
            return false;
        }
        let left = self.canonical(left);
        let right = self.canonical(right);
        self.complementary
            .get(&left)
            .is_some_and(|antonym| *antonym == right)
    }

    /// Whether two adjectives are declared members of one exclusive group:
    /// they are alternatives and cannot both hold.
    /// Returns `true` when `left` is not equal to `right`; `left` is present in `self.group`; `right` is present in `self.group`; `self.group.get(left)` is equal to `self.group.get(right)`.
    pub fn same_group(&self, left: &str, right: &str) -> bool {
        if left == right {
            return false;
        }
        let left = self.canonical(left);
        let right = self.canonical(right);
        let (Some(left), Some(right)) = (self.group.get(&left), self.group.get(&right)) else {
            return false;
        };
        left == right
    }

    pub fn loaded(&self) -> usize {
        self.loaded
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) {
        fs::write(path, text).expect("write");
    }

    #[test]
    fn a_declared_group_is_multi_valued_and_exclusive() {
        let dir = rheo_host::test_support::temp_crate(
            "states-group",
            &[(
                "states.tsv",
                "red\tred\t\t\tcolor\ngreen\tgreen\t\t\tcolor\nblue\tblue\t\t\tcolor\nround\tround\t\t\n",
            )],
        );
        let path = dir.join("states.tsv");
        let states = States::load(&path).expect("states");
        assert!(states.same_group("red", "green"));
        assert!(states.same_group("green", "blue"));
        assert!(!states.same_group("red", "round"));
        assert!(!states.same_group("red", "red"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_state_cannot_belong_to_two_groups() {
        let dir = rheo_host::test_support::temp_crate(
            "states-conflict",
            &[("states.tsv", "red\tred\t\t\tcolor\nred\tred\t\t\tsize\n")],
        );
        let path = dir.join("states.tsv");
        assert!(States::load(&path).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_empty_lexicon_is_a_noop() {
        let states = States::default();
        assert_eq!(states.canonical("pure"), "pure");
        assert!(!states.complementary("pure", "impure"));
    }

    #[test]
    fn canonical_maps_synonyms_and_complementary_fires() {
        let dir = rheo_host::test_support::temp_crate(
            "states-canonical",
            &[(
                "states.tsv",
                "pure\tpure\timpure\tcomplementary\npristine\tpure\t\t\n",
            )],
        );
        let path = dir.join("states.tsv");
        let states = States::load(&path).expect("load");
        assert_eq!(states.canonical("pristine"), "pure");
        assert_eq!(states.canonical("pure"), "pure");
        assert!(states.complementary("pristine", "impure"));
        assert!(states.complementary("impure", "pure"));
        assert!(!states.complementary("pure", "pure"));
        assert_eq!(states.loaded(), 2);
    }

    #[test]
    fn contrary_antonyms_do_not_fire() {
        let dir = rheo_host::test_support::temp_crate(
            "states-contrary",
            &[("states.tsv", "open\topen\tclosed\tcontrary\n")],
        );
        let path = dir.join("states.tsv");
        let states = States::load(&path).expect("load");
        assert!(!states.complementary("open", "closed"));
    }

    #[test]
    fn an_unknown_kind_is_refused() {
        let dir = rheo_host::test_support::temp_crate(
            "states-bad",
            &[("states.tsv", "pure\tpure\timpure\tcomplementry\n")],
        );
        let path = dir.join("states.tsv");
        assert!(States::load(&path).is_err());
    }

    #[test]
    fn a_declared_surface_is_known_and_others_are_not() {
        let states = States::default();
        assert!(!states.declares("red"));
        let dir =
            rheo_host::test_support::temp_crate("states-declares", &[("states.tsv", "red\tred\n")]);
        let path = dir.join("states.tsv");
        let states = States::load(&path).expect("states");
        assert!(states.declares("red"));
        assert!(states.declares("RED"));
        assert!(!states.declares("green"));
        let _ = fs::remove_dir_all(&dir);
    }
}
