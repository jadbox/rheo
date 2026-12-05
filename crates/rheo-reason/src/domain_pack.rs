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
    /// Compile the declared aliases and laws into one canonical program. The
    /// inputs are sorted, so declaration order never changes the hash; a
    /// witness-free alias or law is refused.
    pub fn compile(name: &str, aliases: &[Alias], laws: &[Law]) -> Result<Self, String> {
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
        let mut aliases = aliases.to_vec();
        aliases.sort_by(|a, b| {
            (&a.from, &a.to, &a.span).cmp(&(&b.from, &b.to, &b.span))
        });
        let mut laws = laws.to_vec();
        laws.sort_by(|a, b| {
            (&a.property, &a.subject, a.witness.key()).cmp(&(
                &b.property,
                &b.subject,
                b.witness.key(),
            ))
        });
        let mut body = String::from(
            "sort entity.\npred is_a(entity, entity).\npred associative(entity).\npred commutative(entity).\npred idempotent(entity).\n",
        );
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
