//! S3.1: the same bootstrap compiles two prose domains into one pack law.

use rheo_read::domain::{aliases, bootstrap_aliases};
use rheo_read::wordnet::WordNet;
use rheo_reason::domain_pack::DomainPack;
use std::path::PathBuf;

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn wordnet() -> Option<WordNet> {
    let dir = manifest().join("../../training/lexicons/wordnet-3.1/dict");
    if !dir.is_dir() {
        return None;
    }
    Some(WordNet::load_cached(&dir, Some(&rheo_read::wordnet::shared_cache_dir())).expect("wordnet"))
}

#[test]
fn two_prose_domains_bootstrap_the_same_pack_law() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    for (name, file) in [
        ("taxonomy", "tests/gold/claim-chain.md"),
        ("cue", "tests/gold/claim-cue.md"),
    ] {
        let path = manifest().join(file);
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let pack = bootstrap_aliases(name, file, &text, &wordnet).expect("a pack");
        let aliases = aliases(file, &text, &wordnet);
        println!(
            "{name}: aliases={} hash={:016x}",
            aliases.len(),
            pack.hash
        );
        assert!(
            aliases.len() >= 2,
            "{name} has no definitional aliases: {aliases:?}"
        );
        assert!(pack.check());
        let parsed = DomainPack::parse(&pack.to_text()).expect("the pack round-trips");
        assert_eq!(parsed, pack);
        let knowledge = rheo_reason::evaluate(&pack.program().expect("program")).expect("eval");
        let first = &aliases[0];
        let query = rheo_reason::GroundAtom::new(
            "is_a",
            vec![first.from.clone(), first.to.clone()],
        );
        assert!(
            matches!(knowledge.answer(&query), rheo_reason::Answer::Proven { .. }),
            "{name}: {} is not proven",
            query.key()
        );
    }
}
