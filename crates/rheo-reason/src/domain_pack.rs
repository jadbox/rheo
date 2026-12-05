//! S3.1: a domain pack is a hashed, source-attested theory over the one DSL.
//!
//! A pack does not introduce a second format. It compiles declared sorts,
//! definitional aliases, and algebraic laws into the same `.rhl` program the
//! engine already evaluates, and hashes the body so a tampered pack refuses.
//! An alias or a law is admitted only with a witness: a document span or a
//! deterministic probe verdict. A pack with an empty witness is not built.

use crate::canonical::fnv1a64;
use crate::syntax::{ParseError, Program, parse_program};

/// Where a pack's claim came from. A law is never admitted on assertion.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Witness {
    /// A document span (source:line), the provenance the reader minted.
    Span(String),
    /// A deterministic property probe, named by its live verdict.
    Probe(String),
}

impl Witness {
    fn key(&self) -> &str {
        match self {
            Witness::Span(text) | Witness::Probe(text) => text,
        }
    }

    fn is_empty(&self) -> bool {
        self.key().trim().is_empty()
    }
}

/// A definitional alias: `from is to`, cited by its span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alias {
    pub from: String,
    pub to: String,
    pub span: String,
}

/// An algebraic law over one subject, with its witness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Law {
    pub property: String,
    pub subject: String,
    pub witness: Witness,
}

/// A foreign term the document uses, with its kind (`trait`, `type`, ...).
/// The pack declares the vocabulary; the reader resolves a prose term to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    pub name: String,
    pub kind: String,
    pub span: String,
}

/// A functional key: one subject has one value for `relation`. Declared as a
/// fact; uniqueness is a validation obligation, not an evaluation rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    pub relation: String,
    pub span: String,
}

/// An exclusive partition: one class and its mutually exclusive members.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Partition {
    pub name: String,
    pub members: Vec<String>,
    pub span: String,
}

/// Everything a pack declares. `compile` is the aliases-and-laws shorthand.
#[derive(Debug, Clone, Copy, Default)]
pub struct PackParts<'a> {
    pub terms: &'a [Term],
    pub aliases: &'a [Alias],
    pub laws: &'a [Law],
    pub keys: &'a [Key],
    pub partitions: &'a [Partition],
}

/// The properties a pack admits. A probe table, not free text: a property the
/// engine cannot test is a named refusal.
pub const LAW_PROPERTIES: [&str; 3] = ["associative", "commutative", "idempotent"];

/// A content-addressed domain theory: a canonical body and its FNV-1a hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainPack {
    pub name: String,
    pub body: String,
    pub hash: u64,
}

impl DomainPack {
    /// Compile the declared aliases and laws (the shorthand for a pack with no
    /// terms, keys, or partitions).
    pub fn compile(name: &str, aliases: &[Alias], laws: &[Law]) -> Result<Self, String> {
        Self::compile_parts(
            name,
            &PackParts {
                aliases,
                laws,
                ..PackParts::default()
            },
        )
    }

    /// Compile every declared part into one canonical program. The inputs are
    /// sorted, so declaration order never changes the hash; a witness-free
    /// alias or law, a memberless partition, or a key without a span refuses.
    pub fn compile_parts(name: &str, parts: &PackParts<'_>) -> Result<Self, String> {
        let aliases = parts.aliases;
        let laws = parts.laws;
        if name.is_empty()
            || !name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
        {
            return Err(format!("`{name}` is not a pack name"));
        }
        for alias in aliases {
            if alias.from.trim().is_empty() || alias.to.trim().is_empty() {
                return Err("an alias needs two terms".to_string());
            }
            if alias.span.trim().is_empty() {
                return Err(format!("alias `{} is {}` has no span", alias.from, alias.to));
            }
        }
        for law in laws {
            if law.subject.trim().is_empty() {
                return Err(format!("law `{}` has no subject", law.property));
            }
            if !LAW_PROPERTIES.contains(&law.property.as_str()) {
                return Err(format!("`{}` is not a probe property", law.property));
            }
            if law.witness.is_empty() {
                return Err(format!(
                    "law `{}({})` has no witness",
                    law.property, law.subject
                ));
            }
        }
        for decl in parts.terms {
            if decl.name.trim().is_empty()
                || decl.kind.trim().is_empty()
                || decl.span.trim().is_empty()
            {
                return Err("a term needs a name, a kind, and a span".to_string());
            }
        }
        for key in parts.keys {
            if key.relation.trim().is_empty() || key.span.trim().is_empty() {
                return Err("a key needs a relation and a span".to_string());
            }
        }
        for partition in parts.partitions {
            let members: std::collections::BTreeSet<&str> = partition
                .members
                .iter()
                .map(|member| member.trim())
                .filter(|member| !member.is_empty())
                .collect();
            if partition.name.trim().is_empty()
                || partition.span.trim().is_empty()
                || members.len() < 2
            {
                return Err("a partition needs a name, two members, and a span".to_string());
            }
        }
        let mut aliases = aliases.to_vec();
        aliases.sort_by(|a, b| {
            (&a.from, &a.to, &a.span).cmp(&(&b.from, &b.to, &b.span))
        });
        let mut terms = parts.terms.to_vec();
        terms.sort_by(|a, b| (&a.kind, &a.name, &a.span).cmp(&(&b.kind, &b.name, &b.span)));
        let mut keys = parts.keys.to_vec();
        keys.sort_by(|a, b| (&a.relation, &a.span).cmp(&(&b.relation, &b.span)));
        let mut partitions = parts.partitions.to_vec();
        partitions.sort_by(|a, b| (&a.name, &a.span).cmp(&(&b.name, &b.span)));
        let mut laws = laws.to_vec();
        laws.sort_by(|a, b| {
            (&a.property, &a.subject, a.witness.key()).cmp(&(
                &b.property,
                &b.subject,
                b.witness.key(),
            ))
        });
        let mut body = String::from(
            "sort entity.\npred is_a(entity, entity).\npred associative(entity).\npred commutative(entity).\npred idempotent(entity).\npred kind(entity, entity).\npred key(entity).\npred partition(entity, entity).\n",
        );
        for decl in &terms {
            body.push_str(&format!(
                "fact @src({}) kind({}, {}).\n",
                quote(&decl.span),
                term(&decl.name),
                term(&decl.kind)
            ));
        }
        for key in &keys {
            body.push_str(&format!(
                "fact @src({}) key({}).\n",
                quote(&key.span),
                term(&key.relation)
            ));
        }
        for partition in &partitions {
            let mut members: Vec<&str> = partition
                .members
                .iter()
                .map(|member| member.trim())
                .filter(|member| !member.is_empty())
                .collect();
            members.sort_unstable();
            members.dedup();
            for member in members {
                body.push_str(&format!(
                    "fact @src({}) partition({}, {}).\n",
                    quote(&partition.span),
                    term(&partition.name),
                    term(member)
                ));
            }
        }
        for alias in &aliases {
            body.push_str(&format!(
                "fact @src({}) is_a({}, {}).\n",
                quote(&alias.span),
                term(&alias.from),
                term(&alias.to)
            ));
        }
        for law in &laws {
            body.push_str(&format!(
                "fact @src({}) {}({}).\n",
                quote(law.witness.key()),
                law.property,
                term(&law.subject)
            ));
        }
        // One trailing newline is presentation, not body: `lines()` must
        // reconstruct the same bytes.
        let body = body.trim_end_matches('\n').to_string();
        let hash = fnv1a64(body.as_bytes());
        Ok(Self {
            name: name.to_string(),
            body,
            hash,
        })
    }

    /// The pack's text: a name, the body hash, then the program.
    pub fn to_text(&self) -> String {
        format!(
            "# domain-pack {}\n# hash {:016x}\n{}",
            self.name, self.hash, self.body
        )
    }

    /// Parse a pack and refuse a body whose hash does not match its header. A
    /// tampered body or a rewritten header is one refusal: the digest is a
    /// commitment, not a flag.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        let Some(header) = lines.next() else {
            return Err("an empty pack".to_string());
        };
        let Some(name) = header.strip_prefix("# domain-pack ") else {
            return Err("a pack starts with `# domain-pack <name>`".to_string());
        };
        let Some(hash_line) = lines.next() else {
            return Err("a pack has a hash line".to_string());
        };
        let Some(hex) = hash_line.strip_prefix("# hash ") else {
            return Err("a pack's second line is `# hash <digest>`".to_string());
        };
        let hash = u64::from_str_radix(hex.trim(), 16)
            .map_err(|_| "a pack's hash is 16 hex digits".to_string())?;
        let body: String = lines.collect::<Vec<_>>().join("\n");
        if hash != fnv1a64(body.as_bytes()) {
            return Err("a pack's hash does not match its body".to_string());
        }
        parse_program(&body).map_err(|error| format!("a pack's body does not parse: {error:?}"))?;
        Ok(Self {
            name: name.to_string(),
            body,
            hash,
        })
    }

    /// The digest still commits to the body.
    pub fn check(&self) -> bool {
        self.hash == fnv1a64(self.body.as_bytes())
    }

    /// The one program the engine evaluates.
    pub fn program(&self) -> Result<Program, ParseError> {
        parse_program(&self.body)
    }

    /// The declared terms `(name, kind)` in canonical order.
    pub fn terms(&self) -> Vec<(String, String)> {
        self.facts("kind")
            .into_iter()
            .filter_map(|args| match args.as_slice() {
                [name, kind] => Some((name.clone(), kind.clone())),
                _ => None,
            })
            .collect()
    }

    /// The declared functional keys.
    pub fn keys(&self) -> Vec<String> {
        self.facts("key")
            .into_iter()
            .filter_map(|args| match args.as_slice() {
                [relation] => Some(relation.clone()),
                _ => None,
            })
            .collect()
    }

    /// The declared partition members `(partition, member)`.
    pub fn partitions(&self) -> Vec<(String, String)> {
        self.facts("partition")
            .into_iter()
            .filter_map(|args| match args.as_slice() {
                [name, member] => Some((name.clone(), member.clone())),
                _ => None,
            })
            .collect()
    }

    /// The pack's term for a prose name, case-insensitive and punctuation-free.
    /// A term the pack does not declare is `None`; the reader must not invent
    /// one.
    pub fn resolve(&self, name: &str) -> Option<String> {
        let wanted = name
            .trim()
            .trim_matches('`')
            .trim_matches('[')
            .trim_matches(']')
            .to_lowercase();
        self.terms()
            .into_iter()
            .find(|(term, _)| term.eq_ignore_ascii_case(&wanted))
            .map(|(term, _)| term)
    }

    /// The arguments of every `predicate` fact, in body order.
    fn facts(&self, predicate: &str) -> Vec<Vec<String>> {
        let needle = format!(") {predicate}(");
        let mut out = Vec::new();
        for line in self.body.lines() {
            let Some(at) = line.find(&needle) else {
                continue;
            };
            let rest = &line[at + needle.len()..];
            let Some(rest) = rest.strip_suffix(").") else {
                continue;
            };
            out.push(
                rest.split(',')
                    .map(|arg| {
                        let arg = arg.trim();
                        arg.strip_prefix('"')
                            .and_then(|arg| arg.strip_suffix('"'))
                            .unwrap_or(arg)
                            .to_string()
                    })
                    .collect(),
            );
        }
        out
    }
}

/// A term in a fact: a plain identifier stays bare; anything else is quoted,
/// so a name with a space cannot split an atom.
fn term(name: &str) -> String {
    if !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        name.to_string()
    } else {
        quote(name)
    }
}

/// A `.rhl` string literal.
fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical::GroundAtom;

    fn span() -> Witness {
        Witness::Span("docs/spec.md:12".to_string())
    }

    fn alias(from: &str, to: &str) -> Alias {
        Alias {
            from: from.to_string(),
            to: to.to_string(),
            span: format!("docs/spec.md:{}", from.len()),
        }
    }

    fn law(property: &str, subject: &str) -> Law {
        Law {
            property: property.to_string(),
            subject: subject.to_string(),
            witness: Witness::Probe(format!("probe:{property}:live")),
        }
    }

    #[test]
    fn a_pack_compiles_round_trips_and_evaluates() {
        let pack = DomainPack::compile(
            "arith",
            &[alias("whole", "number"), alias("integer", "number")],
            &[law("associative", "add"), law("commutative", "add")],
        )
        .expect("a valid pack");
        assert!(pack.check());
        let parsed = DomainPack::parse(&pack.to_text()).expect("the pack round-trips");
        assert_eq!(parsed, pack);
        let knowledge = crate::evaluate(&pack.program().expect("program")).expect("evaluate");
        for (predicate, args) in [
            ("is_a", vec!["whole", "number"]),
            ("associative", vec!["add"]),
        ] {
            let query = GroundAtom::new(predicate, args.iter().map(|a| a.to_string()).collect());
            assert!(
                matches!(knowledge.answer(&query), crate::Answer::Proven { .. }),
                "{query:?} is not in the pack"
            );
        }
    }


    #[test]
    fn terms_keys_and_partitions_are_declared_and_resolved() {
        let pack = DomainPack::compile_parts(
            "rust-types",
            &PackParts {
                terms: &[
                    Term {
                        name: "copy".to_string(),
                        kind: "trait".to_string(),
                        span: "docs/types.md:1".to_string(),
                    },
                    Term {
                        name: "sized".to_string(),
                        kind: "trait".to_string(),
                        span: "docs/types.md:2".to_string(),
                    },
                ],
                keys: &[Key {
                    relation: "type_of".to_string(),
                    span: "docs/types.md:3".to_string(),
                }],
                partitions: &[Partition {
                    name: "scalar".to_string(),
                    members: vec!["int".to_string(), "float".to_string()],
                    span: "docs/types.md:4".to_string(),
                }],
                ..PackParts::default()
            },
        )
        .expect("a typed pack");
        assert_eq!(pack.resolve("Copy"), Some("copy".to_string()));
        assert_eq!(pack.resolve("`Sized`"), Some("sized".to_string()));
        assert_eq!(pack.resolve("Unknown"), None);
        assert_eq!(pack.keys(), vec!["type_of".to_string()]);
        assert!(pack
            .partitions()
            .contains(&("scalar".to_string(), "int".to_string())));
        let parsed = DomainPack::parse(&pack.to_text()).expect("round trip");
        assert_eq!(parsed.terms(), pack.terms());
        assert_eq!(parsed.keys(), pack.keys());
        let knowledge = crate::evaluate(&pack.program().expect("program")).expect("evaluate");
        let query =
            crate::GroundAtom::new("kind", vec!["copy".to_string(), "trait".to_string()]);
        assert!(matches!(
            knowledge.answer(&query),
            crate::Answer::Proven { .. }
        ));
    }

    #[test]
    fn declaration_order_does_not_change_the_hash() {
        let a = DomainPack::compile(
            "arith",
            &[alias("whole", "number"), alias("integer", "number")],
            &[law("associative", "add"), law("commutative", "add")],
        )
        .expect("a");
        let b = DomainPack::compile(
            "arith",
            &[alias("integer", "number"), alias("whole", "number")],
            &[law("commutative", "add"), law("associative", "add")],
        )
        .expect("b");
        assert_eq!(a.hash, b.hash);
    }

    #[test]
    fn a_tampered_body_or_header_refuses() {
        let pack = DomainPack::compile("arith", &[alias("whole", "number")], &[])
            .expect("a pack");
        let text = pack.to_text();
        let tampered = text.replace("whole", "part");
        assert!(DomainPack::parse(&tampered).is_err());
        let rewritten = text.replace(&format!("{:016x}", pack.hash), "0");
        assert!(DomainPack::parse(&rewritten).is_err());
    }

    #[test]
    fn an_unwitnessed_or_unprobed_claim_is_refused() {
        let unwitnessed = Alias {
            from: "a".to_string(),
            to: "b".to_string(),
            span: "  ".to_string(),
        };
        assert!(DomainPack::compile("x", &[unwitnessed], &[]).is_err());
        let unknown = Law {
            property: "mortal".to_string(),
            subject: "socrates".to_string(),
            witness: span(),
        };
        assert!(DomainPack::compile("x", &[], &[unknown]).is_err());
        let empty = Law {
            property: "associative".to_string(),
            subject: "add".to_string(),
            witness: Witness::Span(String::new()),
        };
        assert!(DomainPack::compile("x", &[], &[empty]).is_err());
    }
}
