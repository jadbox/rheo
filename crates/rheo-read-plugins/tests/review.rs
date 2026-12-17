//! Review ledger: proposals -> decisions -> profile fragment -> ask.

use rheo_read::cues;
use rheo_read::patterns;
use rheo_read::reader::seed_verbs;
use rheo_read::review;
use rheo_read::wordnet::WordNet;
use rheo_reason::{evaluate, parse_program};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
fn review_accepts_a_new_relation_and_ask_answers_it() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: local WordNet 3.1 not found");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rheo-review-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    let text = dir.join("book.txt");
    fs::write(&text, "=== page 1 ===\nStilgar had killed Agarves.\n").expect("text");
    let roster = dir.join("characters.tsv");
    fs::write(
        &roster,
        "stilgar\tStilgar\tStilgar\nagarves\tAgarves\tAgarves\n",
    )
    .expect("roster");
    let decisions = dir.join("decisions.tsv");
    fs::write(&decisions, "accept p1\n").expect("decisions");

    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let mut verbs = BTreeSet::new();
    for seed in seed_verbs() {
        for form in cues::forms(seed) {
            verbs.insert(form);
        }
    }
    for form in cues::forms("kill") {
        verbs.insert(form);
    }
    let parses = patterns::parse_text(&fs::read_to_string(&text).expect("text"), &verbs);
    let roster_map = review::roster(&roster).expect("roster");
    let proposals = review::propose(&parses, &wordnet, &roster_map);
    assert_eq!(proposals.len(), 1, "{proposals:?}");
    let proposal = &proposals[0];
    assert_eq!(proposal.relation, "kill");
    assert_eq!(
        proposal.roles.get("patient").map(String::as_str),
        Some("agarves")
    );
    assert_eq!(
        proposal.roles.get("agent").map(String::as_str),
        Some("stilgar")
    );

    let decisions = review::decisions(&decisions).expect("decisions");
    let rows = review::apply(&proposals, &decisions);
    let out = dir.join("review");
    let page_scene = BTreeMap::from([(1usize, ("s1".to_string(), 1usize))]);
    review::write_with_scenes(&rows, &out, &page_scene).expect("review");
    assert!(
        fs::read_to_string(out.join("profile.fragment.tsv"))
            .expect("profile")
            .contains("relation\tkill\tkill events\t")
    );
    assert!(
        fs::read_to_string(out.join("events.fragment.tsv"))
            .expect("events")
            .contains("\tkill\t1\tStilgar had killed Agarves.")
    );
    assert!(
        fs::read_to_string(out.join("roles.fragment.tsv"))
            .expect("roles")
            .contains("\tpatient\tagarves")
    );

    let narrative = fs::read_to_string(out.join("narrative.fragment.rhl")).expect("narrative");
    let header = "sort entity.\nsort scene.\nsort event.\nsort kind.\nsort role.\nsort count.\nsort value.\n\
                  pred event(event).\npred event_kind(event, kind).\n\
                  pred event_page(event, count).\npred event_scene(event, scene).\n\
                  pred event_order(event, count).\npred event_quote(event, value).\n\
                  pred event_role(event, role, entity).\n";
    let program = parse_program(&format!("{header}{narrative}")).expect("narrative parses");
    let knowledge = evaluate(&program).expect("narrative evaluates");
    let roles: BTreeSet<(String, String, String)> = knowledge
        .complex
        .iter()
        .filter(|(atom, _)| atom.pred == "event_role" && atom.args.len() == 3)
        .map(|(atom, _)| {
            (
                atom.args[0].clone(),
                atom.args[1].clone(),
                atom.args[2].clone(),
            )
        })
        .collect();
    assert!(roles.contains(&(
        "e_kill_1_p1".to_string(),
        "patient".to_string(),
        "agarves".to_string()
    )));

    // Re-reading the same slice produces the same proposals and ledger.
    let reparsed = patterns::parse_text(&fs::read_to_string(&text).expect("text"), &verbs);
    let reproposed = review::propose(
        &reparsed,
        &wordnet,
        &review::roster(&roster).expect("roster"),
    );
    assert_eq!(proposals, reproposed);
    let again = dir.join("review-again");
    review::write(&rows, &again).expect("review again");
    assert_eq!(
        fs::read_to_string(out.join("review.tsv")).expect("review"),
        fs::read_to_string(again.join("review.tsv")).expect("review again")
    );

    // Ask answers the admitted relation without a Rust change.
    let Some(ask) = ask_binary() else {
        eprintln!("skip ask: target/debug/rheo-llm not built");
        let _ = fs::remove_dir_all(&dir);
        return;
    };
    let profile = dir.join("profile");
    fs::create_dir_all(&profile).expect("profile");
    fs::copy(&roster, profile.join("characters.tsv")).expect("roster copy");
    fs::write(profile.join("scenes.tsv"), "s1\t1\t1\t1\n").expect("scenes");
    fs::write(
        profile.join("profile.tsv"),
        "title\tTest Book\nmatch\ttest book\nentities\tcharacters.tsv\n\
         salience\tmentions\nlimit\t3\nentity_label\tcharacters\n\
         intersection_label\tin both\nentity_query\tmain character\n",
    )
    .expect("base profile");
    let output = Command::new(&ask)
        .arg("ask")
        .arg(&text)
        .arg("who killed Agarves?")
        .arg("--profile")
        .arg(&profile)
        .output()
        .expect("ask before admission");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("refused:"), "{stdout}");

    let relation = fs::read_to_string(out.join("profile.fragment.tsv"))
        .expect("profile fragment")
        .lines()
        .find(|line| line.starts_with("relation\t"))
        .expect("relation line")
        .to_string();
    fs::write(
        profile.join("profile.tsv"),
        format!(
            "title\tTest Book\nmatch\ttest book\nentities\tcharacters.tsv\n\
             events\tevents.fragment.tsv\nroles\troles.fragment.tsv\n\
             scopes\tscenes.tsv\nnarrative\tnarrative.rhl\n\
             salience\tmentions\nlimit\t3\nentity_label\tcharacters\n\
             intersection_label\tin both\nentity_query\tmain character\n{relation}\n"
        ),
    )
    .expect("profile");
    fs::copy(
        out.join("events.fragment.tsv"),
        profile.join("events.fragment.tsv"),
    )
    .expect("events");
    fs::copy(
        out.join("roles.fragment.tsv"),
        profile.join("roles.fragment.tsv"),
    )
    .expect("roles");
    let narrative = fs::read_to_string(out.join("narrative.fragment.rhl")).expect("narrative");
    let header = "sort entity.\nsort scene.\nsort event.\nsort kind.\nsort role.\nsort count.\nsort value.\n\
                  pred entity(entity).\npred display(entity, value).\npred mention(entity, count).\n\
                  pred scene(scene).\npred scene_order(scene, count).\npred scene_pages(scene, count, count).\n\
                  pred event(event).\npred event_kind(event, kind).\npred event_page(event, count).\n\
                  pred event_scene(event, scene).\npred event_order(event, count).\n\
                  pred event_quote(event, value).\npred event_role(event, role, entity).\n\
                  pred coverage(kind, count).\n";
    let base = "fact @src(\"test:profile\") entity(stilgar).\n\
                fact @src(\"test:profile\") display(stilgar, \"Stilgar\").\n\
                fact @src(\"test:mentions\") mention(stilgar, \"1\").\n\
                fact @src(\"test:profile\") entity(agarves).\n\
                fact @src(\"test:profile\") display(agarves, \"Agarves\").\n\
                fact @src(\"test:mentions\") mention(agarves, \"1\").\n\
                fact @src(\"test:profile\") scene(s1).\n\
                fact @src(\"test:profile\") scene_order(s1, \"1\").\n\
                fact @src(\"test:profile\") scene_pages(s1, \"1\", \"1\").\n\
                fact @src(\"test:profile\") coverage(entity, \"2\").\n\
                fact @src(\"test:profile\") coverage(scene, \"1\").\n\
                fact @src(\"test:profile\") coverage(event, \"1\").\n";
    fs::write(
        profile.join("narrative.rhl"),
        format!("{header}{base}{narrative}"),
    )
    .expect("narrative");
    let output = Command::new(ask)
        .arg("ask")
        .arg(&text)
        .arg("who killed Agarves?")
        .arg("--profile")
        .arg(&profile)
        .output()
        .expect("ask");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("Stilgar — p1"), "{stdout}");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn reject_keeps_negative_evidence_and_no_profile_line() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: local WordNet 3.1 not found");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rheo-review-reject-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    let text = dir.join("book.txt");
    fs::write(&text, "=== page 1 ===\nStilgar had killed Agarves.\n").expect("text");
    let roster = dir.join("characters.tsv");
    fs::write(
        &roster,
        "stilgar\tStilgar\tStilgar\nagarves\tAgarves\tAgarves\n",
    )
    .expect("roster");
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let mut verbs = BTreeSet::new();
    for form in cues::forms("kill") {
        verbs.insert(form);
    }
    let parses = patterns::parse_text(&fs::read_to_string(&text).expect("text"), &verbs);
    let proposals = review::propose(&parses, &wordnet, &review::roster(&roster).expect("roster"));
    let decisions = BTreeMap::from([("p1".to_string(), false)]);
    let rows = review::apply(&proposals, &decisions);
    let out = dir.join("review");
    let page_scene = BTreeMap::from([(1usize, ("s1".to_string(), 1usize))]);
    review::write_with_scenes(&rows, &out, &page_scene).expect("review");
    let review_text = fs::read_to_string(out.join("review.tsv")).expect("review");
    assert!(review_text.contains("p1\trejected\tkill"));
    assert!(
        !fs::read_to_string(out.join("profile.fragment.tsv"))
            .expect("profile")
            .contains("relation\t")
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_profile_keeps_the_first_label_when_a_relation_repeats() {
    let dir = std::env::temp_dir().join(format!("rheo-review-duplicate-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    let row = |id: &str, label: &str| review::LedgerRow {
        proposal: review::Proposal {
            id: id.to_string(),
            relation: "kill".to_string(),
            label: label.to_string(),
            cues: vec!["slay".to_string()],
            roles: BTreeMap::from([("agent".to_string(), "stilgar".to_string())]),
            page: 1,
            sentence: "Stilgar had killed Agarves.".to_string(),
            verb: "kill".to_string(),
            voice: "active".to_string(),
        },
        status: "accepted".to_string(),
        reason: String::new(),
    };
    let rows = vec![row("p1", "kill events"), row("p2", "second label")];
    let out = dir.join("review");
    let page_scene = BTreeMap::from([(1usize, ("s1".to_string(), 1usize))]);
    review::write_with_scenes(&rows, &out, &page_scene).expect("review");
    let profile = fs::read_to_string(out.join("profile.fragment.tsv")).expect("profile");
    // `.find` returns the first accepted row; a last-wins index would print
    // `second label`.
    assert!(
        profile.contains("relation\tkill\tkill events\t"),
        "{profile}"
    );
    assert!(!profile.contains("second label"), "{profile}");
    let _ = fs::remove_dir_all(&dir);
}

fn wordnet_dir() -> Option<PathBuf> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    path.is_dir().then_some(path)
}

fn ask_binary() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let mut dir = exe.parent();
    while let Some(parent) = dir {
        let candidate = parent.join("rheo");
        if candidate.is_file() {
            return Some(candidate);
        }
        dir = parent.parent();
    }
    None
}

#[test]
fn review_cli_writes_a_ledger_and_fragments() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: local WordNet 3.1 not found");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rheo-review-cli-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    fs::write(
        dir.join("book.txt"),
        "=== page 1 ===\nStilgar had killed Agarves.\n",
    )
    .expect("text");
    fs::write(
        dir.join("characters.tsv"),
        "stilgar\tStilgar\tStilgar\nagarves\tAgarves\tAgarves\n",
    )
    .expect("roster");
    fs::write(dir.join("verbs.txt"), "kill\n").expect("verbs");
    fs::write(dir.join("decisions.tsv"), "accept p1\n").expect("decisions");
    let out = dir.join("review");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo-read"))
        .arg("--review")
        .arg("--text")
        .arg(dir.join("book.txt"))
        .arg("--roster")
        .arg(dir.join("characters.tsv"))
        .arg("--verbs")
        .arg(dir.join("verbs.txt"))
        .arg("--decisions")
        .arg(dir.join("decisions.tsv"))
        .arg("--out")
        .arg(&out)
        .arg("--wordnet")
        .arg(&wordnet_dir)
        .output()
        .expect("review");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("review: proposals=1 accepted=1 rejected=0 pending=0 pages=1"),
        "{stdout}"
    );
    assert!(out.join("review.tsv").is_file());
    assert!(out.join("profile.fragment.tsv").is_file());
    assert!(
        fs::read_to_string(out.join("coverage.tsv"))
            .expect("coverage")
            .contains("1\t1\t0\t0")
    );
    let _ = fs::remove_dir_all(&dir);
}
