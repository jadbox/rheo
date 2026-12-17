//! S3.1: two unseen domains bootstrap through the same pack code.

use rheo_read::domain::{aliases, bootstrap_aliases};
use rheo_read::ops::{CompactOptions, compact_prose, compact_prose_with_pack};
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
    Some(
        WordNet::load_cached(&dir, Some(&rheo_read::wordnet::shared_cache_dir())).expect("wordnet"),
    )
}

fn hiley() -> Option<String> {
    if let Some(path) = std::env::var_os("RHEO_HILEY_TEXT")
        && let Ok(text) = std::fs::read_to_string(path)
    {
        return Some(text);
    }
    let cache = plugin_api::paths::cache_dir("rheo-llm")
        .join("procress_clifford_algebra-hiley-paper-ac17d68961474570.txt");
    std::fs::read_to_string(cache).ok()
}

fn dzog() -> Option<String> {
    std::fs::read_to_string(manifest().join("../../../dzog3d/README.md")).ok()
}

#[test]
fn two_unseen_domains_bootstrap_through_one_pack_law() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    if let Some(text) = hiley() {
        let aliases = aliases("hiley.txt", &text, &wordnet);
        println!("hiley: aliases={}", aliases.len());
        assert!(
            aliases
                .iter()
                .any(|alias| alias.from == "point" && alias.to.contains("idempotent")),
            "the point is not read as an idempotent: {aliases:?}"
        );
        // The qualified groupoid definition is not a clean bridge.
        assert!(
            aliases
                .iter()
                .all(|alias| !(alias.from == "groupoid" && alias.to == "category")),
            "a qualified definition became a clean alias"
        );
        let pack =
            bootstrap_aliases("hiley", "hiley.txt", &text, &wordnet).expect("the Clifford pack");
        assert!(pack.check());
        assert_eq!(
            DomainPack::parse(&pack.to_text()).expect("round trip"),
            pack
        );
        let point = aliases
            .iter()
            .find(|alias| alias.from == "point")
            .expect("a point alias");
        assert!(pack.derives("is_a", &["point", &point.to]));
    }
    if let Some(text) = dzog() {
        let aliases = aliases("dzog3d/README.md", &text, &wordnet);
        println!("dzog3d: aliases={}", aliases.len());
        assert!(
            aliases
                .iter()
                .any(|alias| alias.from == "camera" && alias.to.contains("observer")),
            "the camera is not read as an observer: {aliases:?}"
        );
        let pack = bootstrap_aliases("dzog3d", "dzog3d/README.md", &text, &wordnet)
            .expect("the graphics pack");
        assert!(pack.check());
        assert!(pack.derives("is_a", &["camera", "observer idempotent"]));

        // The pack alias is the bridge between two document claims. A clean
        // noun bridge (surface -> distinction) is the measured case; the
        // camera alias's "observer idempotent" head is an adjective and the
        // chain rule refuses it.
        let doc = "The wall is a surface.\nThe wall is a distinction.";
        let opts = CompactOptions::default();
        let bare = compact_prose(doc, &wordnet, None, opts.clone()).expect("bare");
        let fed = compact_prose_with_pack(doc, &wordnet, None, opts, Some(&pack)).expect("fed");
        let chains = |report: &rheo_read::ops::CompactReport| {
            report
                .entailments
                .iter()
                .filter(|edge| edge.rule_id == "definitional-chain")
                .count()
        };
        // The guide's appositive packs three clauses; `surface -> distinction`
        // is a clean noun alias, so the pack bridges the document's own
        // "The wall is a surface" to "distinction". The camera alias's head
        // ("observer idempotent") is an adjective and does not bridge, which
        // `pack_reading.rs` pins separately.
        assert_eq!(chains(&bare), 0, "the bridge must come from the pack");
        assert_eq!(
            chains(&fed),
            1,
            "the guide's clean alias bridges the document"
        );
    }
}
