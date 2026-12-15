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

/// A relation the pack declares: `pred name(entity, ...)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relation {
    pub name: String,
    pub arity: usize,
    pub span: String,
}

/// A model fact: the domain data a declared rule derives over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    pub pred: String,
    pub args: Vec<String>,
    pub span: String,
}

/// A rule the pack states in the one DSL. The rule is domain data: the pack
/// author writes the sentence-to-rule binding, the engine evaluates it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleDecl {
    pub text: String,
    pub span: String,
    /// The graph projection: when a document states `X <premise>` and
    /// `X <conclusion>`, the pack law cites the conclusion. Empty means the
    /// rule is evaluated only by `derives`, not by a document chain.
    pub premise: String,
    pub conclusion: String,
}

/// A prose term and the code symbol it names. The binding is domain data: the
/// pack says which symbol a phrase means; the engine does not guess.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub prose: String,
    pub symbol: String,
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
    pub relations: &'a [Relation],
    pub facts: &'a [Fact],
    pub rules: &'a [RuleDecl],
    pub bindings: &'a [Binding],
}

/// The properties a pack admits. A probe table, not free text: a property the
/// engine cannot test is a named refusal.
pub const LAW_PROPERTIES: [&str; 3] = ["associative", "commutative", "idempotent"];

/// The built-in relation vocabulary every compiled pack declares. One table:
/// the compiler writes it and learners must not redefine a term with this
/// name under a conflicting kind.
pub const BUILTIN_RELATIONS: [(&str, usize); 9] = [
    ("is_a", 2),
    ("associative", 1),
    ("commutative", 1),
    ("idempotent", 1),
    ("kind", 2),
    ("key", 1),
    ("partition", 2),
    ("inherits", 2),
    ("binds", 2),
];

pub fn is_builtin_relation(name: &str) -> bool {
    BUILTIN_RELATIONS
        .iter()
        .any(|(relation, _)| *relation == name)
}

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
        let mut relations = parts.relations.to_vec();
        relations.sort_by(|a, b| (&a.name, &a.span).cmp(&(&b.name, &b.span)));
        for relation in &relations {
            if !crate::block::identifier(&relation.name)
                || !(1..=3).contains(&relation.arity)
                || relation.span.trim().is_empty()
            {
                return Err(format!("`{}` is not a declared relation", relation.name));
            }
        }
        let arity: std::collections::BTreeMap<&str, usize> = relations
            .iter()
            .map(|relation| (relation.name.as_str(), relation.arity))
            .collect();
        let mut facts = parts.facts.to_vec();
        facts.sort_by(|a, b| (&a.pred, &a.args, &a.span).cmp(&(&b.pred, &b.args, &b.span)));
        for fact in &facts {
            let Some(expected) = arity.get(fact.pred.as_str()) else {
                return Err(format!("fact `{}` uses an undeclared relation", fact.pred));
            };
            if fact.args.len() != *expected
                || fact.args.iter().any(|arg| arg.trim().is_empty())
                || fact.span.trim().is_empty()
            {
                return Err(format!("fact `{}` has the wrong arity or no span", fact.pred));
            }
        }
        // A functional key holds one value for one subject. The last argument
        // is the value; a second value for the same subject refuses the pack.
        for key in parts.keys {
            let rows: Vec<&Fact> = facts
                .iter()
                .filter(|fact| fact.pred == key.relation)
                .collect();
            for (index, left) in rows.iter().enumerate() {
                for right in rows.iter().skip(index + 1) {
                    let (Some((left_value, left_subject)), Some((right_value, right_subject))) =
                        (left.args.split_last(), right.args.split_last())
                    else {
                        continue;
                    };
                    if left_subject == right_subject && left_value != right_value {
                        return Err(format!(
                            "key `{}` has two values for {:?}",
                            key.relation, left_subject
                        ));
                    }
                }
            }
        }
        // A partition member belongs to one partition. A member in two
        // partitions is not exclusive.
        let mut member_of: std::collections::BTreeMap<&str, &str> =
            std::collections::BTreeMap::new();
        for partition in parts.partitions {
            for member in &partition.members {
                let member = member.trim();
                if member.is_empty() {
                    continue;
                }
                if let Some(other) = member_of.insert(member, &partition.name)
                    && other != partition.name
                {
                    return Err(format!(
                        "partition member `{member}` is in `{other}` and `{}`",
                        partition.name
                    ));
                }
            }
        }
        let mut bindings = parts.bindings.to_vec();
        bindings.sort_by(|a, b| (&a.prose, &a.symbol).cmp(&(&b.prose, &b.symbol)));
        let mut prose_symbol: std::collections::BTreeMap<&str, &str> =
            std::collections::BTreeMap::new();
        for binding in &bindings {
            if binding.prose.trim().is_empty()
                || binding.symbol.trim().is_empty()
                || binding.span.trim().is_empty()
                || !symbol_ok(&binding.symbol)
            {
                return Err(format!(
                    "binding `{} -> {}` is not a prose term and a code symbol",
                    binding.prose, binding.symbol
                ));
            }
            if let Some(other) = prose_symbol.insert(binding.prose.trim(), &binding.symbol)
                && other != binding.symbol
            {
                return Err(format!(
                    "prose term `{}` names two symbols",
                    binding.prose
                ));
            }
        }
        let mut rules = parts.rules.to_vec();
        rules.sort_by(|a, b| (&a.text, &a.span).cmp(&(&b.text, &b.span)));
        for rule in &rules {
            if rule.text.trim().is_empty() || rule.span.trim().is_empty() {
                return Err("a rule needs a text and a span".to_string());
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
            "sort entity.\npred is_a(entity, entity).\npred associative(entity).\npred commutative(entity).\npred idempotent(entity).\npred kind(entity, entity).\npred key(entity).\npred partition(entity, entity).\npred inherits(entity, entity).\npred binds(entity, entity).\n",
        );
        for relation in &relations {
            let args = vec!["entity"; relation.arity].join(", ");
            body.push_str(&format!("pred {}({args}).\n", relation.name));
        }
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
        for fact in &facts {
            let args = fact
                .args
                .iter()
                .map(|arg| term(arg))
                .collect::<Vec<_>>()
                .join(", ");
            body.push_str(&format!(
                "fact @src({}) {}({args}).\n",
                quote(&fact.span),
                fact.pred
            ));
        }
        for binding in &bindings {
            body.push_str(&format!(
                "fact @src({}) binds({}, {}).\n",
                quote(&binding.span),
                term(&binding.prose),
                term(&binding.symbol)
            ));
        }
        for rule in &rules {
            body.push_str(&format!(
                "rule @src({}) {}.\n",
                quote(&rule.span),
                rule.text.trim().trim_end_matches('.')
            ));
            if !rule.premise.trim().is_empty() && !rule.conclusion.trim().is_empty() {
                body.push_str(&format!(
                    "fact @src({}) inherits({}, {}).\n",
                    quote(&rule.span),
                    term(&rule.premise),
                    term(&rule.conclusion)
                ));
            }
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
    /// Returns `true` when `self.hash` is the FNV-1a hash of `self.body.as_bytes()`.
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

    /// The prose↔code bindings `(prose, symbol)`, read back from the body.
    pub fn bindings(&self) -> Vec<(String, String)> {
        self.facts("binds")
            .into_iter()
            .filter_map(|args| match args.as_slice() {
                [prose, symbol] => Some((prose.clone(), symbol.clone())),
                _ => None,
            })
            .collect()
    }

    /// The code symbol a prose term names, case-insensitive and
    /// punctuation-free. An unbound term is `None`.
    pub fn resolve_symbol(&self, prose: &str) -> Option<String> {
        let wanted = prose
            .trim()
            .trim_matches('`')
            .trim_matches('[')
            .trim_matches(']')
            .to_lowercase();
        self.bindings()
            .into_iter()
            .find(|(term, _)| term.eq_ignore_ascii_case(&wanted))
            .map(|(_, symbol)| symbol)
    }

    /// The graph-visible laws `(premise, conclusion)`, read back from the body.
    pub fn inheritances(&self) -> Vec<(String, String)> {
        self.facts("inherits")
            .into_iter()
            .filter_map(|args| match args.as_slice() {
                [premise, conclusion] => Some((premise.clone(), conclusion.clone())),
                _ => None,
            })
            .collect()
    }

    /// The pack's definitional aliases `(from, to)`, read back from the body.
    pub fn aliases(&self) -> Vec<(String, String)> {
        self.facts("is_a")
            .into_iter()
            .filter_map(|args| match args.as_slice() {
                [from, to] => Some((from.clone(), to.clone())),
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

    /// Whether the pack's model and rules prove a ground atom. The rules are
    /// domain data; the engine derives the answer.
    pub fn derives(&self, pred: &str, args: &[&str]) -> bool {
        let Ok(program) = self.program() else {
            return false;
        };
        let Ok(knowledge) = crate::evaluate(&program) else {
            return false;
        };
        let query = crate::GroundAtom::new(
            pred,
            args.iter().map(|arg| arg.to_string()).collect(),
        );
        matches!(
            knowledge.answer(&query),
            crate::Answer::Proven { .. }
        )
    }

    /// Every ground fact in the packed body as `(predicate, args)`.
    pub fn fact_rows(&self) -> Vec<(String, Vec<String>)> {
        let mut out = Vec::new();
        for line in self.body.lines() {
            let Some(rest) = line.strip_prefix("fact @src(") else {
                continue;
            };
            let Some(close) = rest.find(") ") else {
                continue;
            };
            let after = &rest[close + 2..];
            let after = after.strip_suffix('.').unwrap_or(after);
            let Some(open) = after.find('(') else {
                continue;
            };
            let Some(end) = after.rfind(')') else {
                continue;
            };
            if end < open {
                continue;
            }
            let pred = after[..open].trim().to_string();
            let args = after[open + 1..end]
                .split(',')
                .map(|arg| {
                    let arg = arg.trim();
                    arg.strip_prefix('"')
                        .and_then(|arg| arg.strip_suffix('"'))
                        .unwrap_or(arg)
                        .to_string()
                })
                .collect();
            out.push((pred, args));
        }
        out
    }

    /// Rules in the packed body as `(span, formula)`.
    pub fn rules(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for line in self.body.lines() {
            let Some(rest) = line.strip_prefix("rule @src(\"") else {
                continue;
            };
            let Some(close) = rest.find("\") ") else {
                continue;
            };
            let span = rest[..close].to_string();
            let formula = rest[close + 3..]
                .trim()
                .trim_end_matches('.')
                .to_string();
            if !formula.is_empty() {
                out.push((span, formula));
            }
        }
        out
    }

    /// The typed role expectations an authored core pack declares:
    /// `(host_kind, role, expected_kind)` from `expects/3` facts.
    pub fn role_expectations(&self) -> Vec<(String, String, String)> {
        self.facts("expects")
            .into_iter()
            .filter_map(|args| match args.as_slice() {
                [host, role, expected] => {
                    Some((host.clone(), role.clone(), expected.clone()))
                }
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

/// A code symbol: an identifier, optionally qualified by `::`.
fn symbol_ok(symbol: &str) -> bool {
    !symbol.is_empty()
        && symbol
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == ':')
        && !symbol.starts_with(':')
        && !symbol.ends_with(':')
        && !symbol.contains(":::")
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
    fn the_pack_rules_derive_from_the_type_model() {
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
                relations: &[
                    Relation {
                        name: "type_of".to_string(),
                        arity: 2,
                        span: "docs/types.md:4".to_string(),
                    },
                    Relation {
                        name: "implements".to_string(),
                        arity: 2,
                        span: "docs/types.md:5".to_string(),
                    },
                    Relation {
                        name: "copied".to_string(),
                        arity: 1,
                        span: "docs/types.md:6".to_string(),
                    },
                    Relation {
                        name: "movable".to_string(),
                        arity: 1,
                        span: "docs/types.md:7".to_string(),
                    },
                ],
                facts: &[
                    Fact {
                        pred: "type_of".to_string(),
                        args: vec!["handle".to_string(), "i32".to_string()],
                        span: "docs/types.md:8".to_string(),
                    },
                    Fact {
                        pred: "implements".to_string(),
                        args: vec!["i32".to_string(), "copy".to_string()],
                        span: "docs/types.md:9".to_string(),
                    },
                    Fact {
                        pred: "type_of".to_string(),
                        args: vec!["buf".to_string(), "u32".to_string()],
                        span: "docs/types.md:10".to_string(),
                    },
                    Fact {
                        pred: "implements".to_string(),
                        args: vec!["u32".to_string(), "sized".to_string()],
                        span: "docs/types.md:11".to_string(),
                    },
                ],
                rules: &[
                    RuleDecl {
                        text: "copied(?v) :- type_of(?v, ?t), implements(?t, copy).".to_string(),
                        span: "expressions.md:200".to_string(),
                        premise: String::new(),
                        conclusion: String::new(),
                    },
                    RuleDecl {
                        text: "movable(?v) :- type_of(?v, ?t), implements(?t, sized).".to_string(),
                        span: "expressions.md:203".to_string(),
                        premise: String::new(),
                        conclusion: String::new(),
                    },
                ],
                ..PackParts::default()
            },
        )
        .expect("the type pack");
        assert!(pack.derives("copied", &["handle"]));
        assert!(pack.derives("movable", &["buf"]));
        assert!(!pack.derives("copied", &["buf"]));
        let parsed = DomainPack::parse(&pack.to_text()).expect("round trip");
        assert!(parsed.derives("copied", &["handle"]));
        assert!(!parsed.derives("movable", &["handle"]));
    }


    #[test]
    fn a_key_with_two_values_refuses_the_pack() {
        let result = DomainPack::compile_parts(
            "bad-key",
            &PackParts {
                keys: &[Key {
                    relation: "type_of".to_string(),
                    span: "pack:key".to_string(),
                }],
                relations: &[Relation {
                    name: "type_of".to_string(),
                    arity: 2,
                    span: "pack:rel".to_string(),
                }],
                facts: &[
                    Fact {
                        pred: "type_of".to_string(),
                        args: vec!["a".to_string(), "i32".to_string()],
                        span: "pack:f1".to_string(),
                    },
                    Fact {
                        pred: "type_of".to_string(),
                        args: vec!["a".to_string(), "u32".to_string()],
                        span: "pack:f2".to_string(),
                    },
                ],
                ..PackParts::default()
            },
        );
        assert!(result.is_err(), "a functional key accepted two values");
    }

    #[test]
    fn a_partition_member_in_two_partitions_refuses_the_pack() {
        let result = DomainPack::compile_parts(
            "bad-partition",
            &PackParts {
                partitions: &[
                    Partition {
                        name: "number".to_string(),
                        members: vec!["int".to_string(), "float".to_string()],
                        span: "pack:p1".to_string(),
                    },
                    Partition {
                        name: "scalar".to_string(),
                        members: vec!["int".to_string(), "bool".to_string()],
                        span: "pack:p2".to_string(),
                    },
                ],
                ..PackParts::default()
            },
        );
        assert!(result.is_err(), "a member was in two partitions");
    }


    #[test]
    fn a_prose_term_resolves_to_its_code_symbol() {
        let pack = DomainPack::compile_parts(
            "rust-lex",
            &PackParts {
                bindings: &[Binding {
                    prose: "identifier".to_string(),
                    symbol: "is_ident".to_string(),
                    span: "pack:symbols:1".to_string(),
                }],
                ..PackParts::default()
            },
        )
        .expect("the symbol pack");
        assert_eq!(
            pack.resolve_symbol("Identifier"),
            Some("is_ident".to_string())
        );
        assert_eq!(pack.resolve_symbol("unknown"), None);
        assert_eq!(
            pack.bindings(),
            vec![("identifier".to_string(), "is_ident".to_string())]
        );
        let parsed = DomainPack::parse(&pack.to_text()).expect("round trip");
        assert_eq!(
            parsed.resolve_symbol("identifier"),
            Some("is_ident".to_string())
        );
        let duplicate = DomainPack::compile_parts(
            "dup",
            &PackParts {
                bindings: &[
                    Binding {
                        prose: "identifier".to_string(),
                        symbol: "is_ident".to_string(),
                        span: "pack:a".to_string(),
                    },
                    Binding {
                        prose: "identifier".to_string(),
                        symbol: "is_identifier".to_string(),
                        span: "pack:b".to_string(),
                    },
                ],
                ..PackParts::default()
            },
        );
        assert!(duplicate.is_err(), "one prose term named two symbols");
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
