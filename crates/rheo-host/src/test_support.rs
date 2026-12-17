//! Shared integration-test fixtures (P7.3): one temp-crate writer for every
//! crate's tests instead of a copied `fixture()` per file. Behind the
//! `test-support` feature; dev-dependents opt in.

use std::path::PathBuf;

/// A fresh temp directory `rheo-{tag}-{pid}` populated with `files`
/// ((relative path, content) pairs), parent directories created.
pub fn temp_crate(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("fixture dir");
    for (relative, content) in files {
        let path = dir.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("fixture dir");
        }
        std::fs::write(&path, content).expect("fixture file");
    }
    dir
}

/// The standard throwaway crate manifest: a package outside any workspace.
pub fn cargo_toml(name: &str) -> String {
    format!(
        "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n"
    )
}

/// A scratch model directory with the tracked writing guide and one valid
/// Clifford domain model, for service/CLI writing-route tests.
pub fn writing_model_dir(tag: &str) -> PathBuf {
    use crate::domain::{
        Concept, DOMAIN_TIER_INFERRED, DomainFact, DomainLaw, DomainModel, DomainProvenance,
        DomainRecord, DomainRelation, DomainScope,
    };
    use rheo_reason::domain_pack::{
        DomainPack, Fact as PackFact, PackParts, Relation as PackRelation, RuleDecl,
        Term as PackTerm,
    };
    let dir = temp_crate(tag, &[]);
    let guide = r#"# Writing Shapes
license: CC-BY-4.0

```rheo-form paragraph
slots: claim: claim required, evidence: span* required, explanation: explanation optional
requires: claim.required
order: claim -> evidence -> explanation
grounding: claim => finding; span => source-span
renderer: paragraph_default
```
"#;
    std::fs::write(dir.join("writing-guide.md"), guide).expect("guide");
    let provenance = DomainProvenance {
        source: "blessed:clifford-algebra".to_string(),
        source_hash: "hash-model".to_string(),
        kind: "blessed".to_string(),
        locator: "pack:1".to_string(),
        license: "curated".to_string(),
    };
    let concepts = vec![
        Concept {
            name: "clifford_algebra".to_string(),
            kind: "algebraic_structure".to_string(),
        },
        Concept {
            name: "carrier".to_string(),
            kind: "vector_space".to_string(),
        },
        Concept {
            name: "quadratic_form".to_string(),
            kind: "quadratic_form".to_string(),
        },
        Concept {
            name: "scalar".to_string(),
            kind: "field".to_string(),
        },
        Concept {
            name: "vector".to_string(),
            kind: "type".to_string(),
        },
    ];
    let relations = vec![
        DomainRelation {
            kind: "has_component".to_string(),
            from: "clifford_algebra".to_string(),
            to: "carrier".to_string(),
        },
        DomainRelation {
            kind: "has_component".to_string(),
            from: "clifford_algebra".to_string(),
            to: "quadratic_form".to_string(),
        },
        DomainRelation {
            kind: "specializes".to_string(),
            from: "clifford_algebra".to_string(),
            to: "algebraic_structure".to_string(),
        },
    ];
    let laws = vec![DomainLaw {
        name: "square_law".to_string(),
        formula: "square_law(?x) :- vector(?x), element_of(?x, carrier)".to_string(),
        kind: "rule".to_string(),
    }];
    let facts = vec![
        DomainFact {
            pred: "vector".to_string(),
            args: vec!["v".to_string()],
        },
        DomainFact {
            pred: "element_of".to_string(),
            args: vec!["v".to_string(), "carrier".to_string()],
        },
    ];
    let span = format!("{}:{}", provenance.source, provenance.locator);
    let terms: Vec<PackTerm> = concepts
        .iter()
        .map(|concept| PackTerm {
            name: concept.name.clone(),
            kind: concept.kind.clone(),
            span: span.clone(),
        })
        .collect();
    let pack_relations: Vec<PackRelation> = [
        "has_component",
        "specializes",
        "vector",
        "element_of",
        "square_law",
    ]
    .iter()
    .map(|name| PackRelation {
        name: (*name).to_string(),
        arity: if *name == "vector" || *name == "square_law" {
            1
        } else {
            2
        },
        span: span.clone(),
    })
    .collect();
    let pack_facts: Vec<PackFact> = facts
        .iter()
        .map(|fact| PackFact {
            pred: fact.pred.clone(),
            args: fact.args.clone(),
            span: span.clone(),
        })
        .collect();
    let rules: Vec<RuleDecl> = laws
        .iter()
        .map(|law| RuleDecl {
            text: law.formula.clone(),
            span: span.clone(),
            premise: String::new(),
            conclusion: String::new(),
        })
        .collect();
    let pack = DomainPack::compile_parts(
        "domain-clifford_algebra",
        &PackParts {
            terms: &terms,
            relations: &pack_relations,
            facts: &pack_facts,
            rules: &rules,
            ..PackParts::default()
        },
    )
    .expect("test pack");
    let mut record = DomainRecord {
        id: String::new(),
        name: "clifford_algebra".to_string(),
        display: "clifford algebra".to_string(),
        kind: "algebraic_structure".to_string(),
        concepts,
        signatures: Vec::new(),
        laws,
        relations,
        facts,
        pack_name: "domain-clifford_algebra".to_string(),
        pack_text: pack.to_text(),
        pack_hash: pack.hash,
        tier: DOMAIN_TIER_INFERRED.to_string(),
        scope: DomainScope::Shared,
        provenance: vec![provenance],
        licensed_quotes: Vec::new(),
        admission: None,
        expectation_id: "expectation_1".to_string(),
        receipt_id: "receipt_1".to_string(),
    };
    record.id = record.compute_id();
    let mut model = DomainModel::empty();
    model.domains.push(record);
    model.normalize();
    model.model_id = model.compute_id();
    std::fs::write(
        dir.join("domain-model.rheom"),
        serde_json::to_string_pretty(&model).expect("model json"),
    )
    .expect("model");
    dir
}
