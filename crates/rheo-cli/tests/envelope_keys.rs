//! P2 8.1: one document query returns the same outer envelope on the CLI and
//! the service. The two surfaces share the fake reader, the fixture, and the
//! key contract, so a drift on either side fails one assertion.

#![cfg(unix)]

use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const ENVELOPE: &str = include_str!("../../rheo-effect/tests/fixtures/parity-envelope.json");

const PROFILE_TEXT: &str = "=== page 1 ===\nTest Book\nAlia was possessed by Paul.\n";
const PROFILE_CHARACTERS: &str = "alia\tAlia\tAlia\npaul\tPaul\tPaul\n";
const PROFILE_EVENTS: &str = "e_alia_possession\tpossession\t1\tAlia was possessed by Paul\n";
const PROFILE_ROLES: &str = "e_alia_possession\tpatient\talia\ne_alia_possession\tagent\tpaul\n";
const PROFILE_SCENES: &str = "a\t1\t1\t1\n";
const PROFILE_CUES: &str = "possession\ttaken over\tseed\n";
const PROFILE: &str = "title\tTest Book\nmatch\ttest book\nnarrative\tnarrative.rhl\n\
entities\tcharacters.tsv\nevents\tevents.tsv\nroles\troles.tsv\ncue_lexicon\tcues.tsv\n\
scopes\tscenes.tsv\nsalience\tmentions\nlimit\t3\nentity_label\tmain characters\n\
intersection_label\tin both\nentity_query\tmain character|central character|protagonist\n\
negation\tnot|never|no|nor|without|n't|cannot\n\
reported\tsaid|says|told|tell|asked|asks|claimed|claims|believed|believes|reported|reports|announced|wrote|writes|allegedly|supposedly\n\
modal\tif|unless|suppose|supposing|would|could|might|may|will|shall|should\n\
pronoun\the|him|his|she|her|hers|it|its|they|them|their|theirs|who|whom|which\n\
clause\tas|while|because|though|although|but|if|unless|when|after|before\n\
passive\twas|were|is|are|been|being|be|by\nfuture\twill|shall|tomorrow|next|going\n\
conditional\tif|unless|suppose|supposing|would|could|might|may|should\n\
relation\tpossession\tpossession events\tpossessed|possesses|possession\tpatient|agent\tagent=possessed|possess|possesses\n";
const PROFILE_NARRATIVE: &str = "sort entity.\nsort scene.\nsort event.\nsort kind.\nsort count.\nsort value.\nsort role.\npred entity(entity).\npred display(entity, value).\npred mention(entity, count).\npred scene(scene).\npred scene_order(scene, count).\npred scene_pages(scene, count, count).\npred event(event).\npred event_kind(event, kind).\npred event_page(event, count).\npred event_scene(event, scene).\npred event_order(event, count).\npred event_quote(event, value).\npred event_role(event, role, entity).\npred coverage(kind, count).\nfact @src(\"test:profile\") entity(alia).\nfact @src(\"test:profile\") display(alia, \"Alia\").\nfact @src(\"test:mentions\") mention(alia, \"1\").\nfact @src(\"test:profile\") entity(paul).\nfact @src(\"test:profile\") display(paul, \"Paul\").\nfact @src(\"test:mentions\") mention(paul, \"1\").\nfact @src(\"test:profile\") scene(a).\nfact @src(\"test:profile\") scene_order(a, \"1\").\nfact @src(\"test:profile\") scene_pages(a, \"1\", \"1\").\nfact @src(\"test:p1\") event(e_alia_possession).\nfact @src(\"test:p1\") event_kind(e_alia_possession, possession).\nfact @src(\"test:p1\") event_page(e_alia_possession, \"1\").\nfact @src(\"test:p1\") event_scene(e_alia_possession, a).\nfact @src(\"test:p1\") event_order(e_alia_possession, \"1\").\nfact @src(\"test:p1\") event_quote(e_alia_possession, \"Alia was possessed by Paul\").\nfact @src(\"test:p1\") event_role(e_alia_possession, patient, alia).\nfact @src(\"test:p1\") event_role(e_alia_possession, agent, paul).\nfact @src(\"test:profile\") coverage(entity, \"2\").\nfact @src(\"test:profile\") coverage(scene, \"1\").\nfact @src(\"test:profile\") coverage(event, \"1\").\n";

/// The profile fixture is the CLI's own dossier: the service must return the
/// same answer row, not a second profile projection.
fn profile_setup(dir: &Path) -> (PathBuf, PathBuf) {
    let profile = dir.join("profile");
    fs::create_dir_all(&profile).expect("profile dir");
    let document = dir.join("book.txt");
    fs::write(&document, PROFILE_TEXT).expect("book");
    fs::write(profile.join("characters.tsv"), PROFILE_CHARACTERS).expect("characters");
    fs::write(profile.join("events.tsv"), PROFILE_EVENTS).expect("events");
    fs::write(profile.join("roles.tsv"), PROFILE_ROLES).expect("roles");
    fs::write(profile.join("scenes.tsv"), PROFILE_SCENES).expect("scenes");
    fs::write(profile.join("cues.tsv"), PROFILE_CUES).expect("cues");
    fs::write(profile.join("profile.tsv"), PROFILE).expect("profile");
    fs::write(profile.join("narrative.rhl"), PROFILE_NARRATIVE).expect("narrative");
    (document, profile)
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-envelope-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch");
    dir
}

/// The reader is the one writer of the envelope; the fake keeps the test
/// independent of the lexicon and the corpus.
fn fake_reader(dir: &Path) -> PathBuf {
    let fake = dir.join("rheo-read");
    let script = format!(
        "#!/bin/sh\ncase \"$*\" in *--json*) printf '%s\\n' '{ENVELOPE}' ;; *) printf 'reader answer\\n' ;; esac\n"
    );
    fs::write(&fake, script).expect("script");
    let mut permissions = fs::metadata(&fake).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&fake, permissions).expect("chmod");
    fake
}

fn keys(value: &Value) -> Vec<String> {
    let mut keys: Vec<String> = value
        .as_object()
        .expect("an envelope object")
        .keys()
        .cloned()
        .collect();
    keys.sort();
    keys
}

fn expected_keys() -> Vec<String> {
    let mut keys: Vec<String> = rheo_effect::ENVELOPE_KEYS
        .iter()
        .map(|key| key.to_string())
        .collect();
    keys.sort();
    keys
}

fn cli_envelope(dir: &Path, fake: &Path, document: &Path) -> Value {
    let prompt = format!("@{} who was possessed?", document.display());
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(root())
        .env("RHEO_READ_BIN", fake)
        .args(["ask", &prompt, "--json"])
        .output()
        .expect("rheo runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(stdout.trim())
        .unwrap_or_else(|_| panic!("not one envelope from {}: {stdout}", dir.display()))
}

#[test]
fn the_cli_returns_the_shared_outer_envelope() {
    let dir = scratch("cli");
    let document = dir.join("note.md");
    fs::write(&document, "# Note\n\nThe pump is off.\n").expect("doc");
    let fake = fake_reader(&dir);

    let value = cli_envelope(&dir, &fake, &document);
    assert_eq!(keys(&value), expected_keys(), "{value}");
    assert_eq!(value["status"], "ok", "{value}");
    assert_eq!(value["rows"][0]["detail"], "three deaths", "{value}");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_cli_and_the_service_return_the_same_envelope() {
    let dir = scratch("pair");
    let document = dir.join("note.md");
    fs::write(&document, "# Note\n\nThe pump is off.\n").expect("doc");
    let fake = fake_reader(&dir);
    let library = dir.join("library");
    fs::create_dir_all(&library).expect("library");
    let state = dir.join("state");

    let probe = TcpListener::bind("127.0.0.1:0").expect("free port");
    let bind = probe.local_addr().expect("addr").to_string();
    drop(probe);

    let started = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_READ_BIN", &fake)
        .env("RHEO_LEXICONS", root().join("training/lexicons"))
        .args(["serve", "start", "--bind", &bind, "--root"])
        .arg(&dir)
        .arg("--state-dir")
        .arg(&state)
        .arg("--log")
        .arg(dir.join("serve.log"))
        .args(["--reader", "note.md"])
        .stdin(Stdio::null())
        .output()
        .expect("serve start");
    assert!(
        started.status.success(),
        "start failed: {}{}",
        String::from_utf8_lossy(&started.stdout),
        String::from_utf8_lossy(&started.stderr)
    );

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut healthy = false;
    while Instant::now() < deadline {
        if TcpStream::connect(&bind).is_ok() {
            healthy = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    let (status, answer) = if healthy {
        post_json(
            &bind,
            "/v1/chat/completions",
            json!({
                "model": "rheo-llm",
                "response_format": {"type": "json_object"},
                "messages": [{"role": "user", "content": "who was possessed?"}]
            }),
        )
    } else {
        (0, Value::Null)
    };

    let stopped = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["serve", "stop", "--bind", &bind, "--state-dir"])
        .arg(&state)
        .status();
    let _ = stopped;
    let _ = fs::remove_dir_all(&dir);

    assert!(healthy, "the service did not start");
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or_else(|| panic!("no content: {answer}"));
    let service: Value =
        serde_json::from_str(content).unwrap_or_else(|_| panic!("not one envelope: {content}"));

    let dir = scratch("pair-cli");
    let document = dir.join("note.md");
    fs::write(&document, "# Note\n\nThe pump is off.\n").expect("doc");
    let fake = fake_reader(&dir);
    let cli = cli_envelope(&dir, &fake, &document);
    let _ = fs::remove_dir_all(&dir);

    assert_eq!(keys(&cli), expected_keys(), "{cli}");
    assert_eq!(keys(&service), keys(&cli), "service: {service}\ncli: {cli}");
    assert_eq!(
        service["rows"][0]["detail"], cli["rows"][0]["detail"],
        "service: {service}\ncli: {cli}"
    );
    assert_eq!(cli["rows"][0]["detail"], "three deaths", "{cli}");
}

#[test]
fn the_cli_and_the_profile_service_return_the_same_envelope() {
    // 8-A4: a `--profile` request is the CLI's answer. The service runs the
    // same command and passes the envelope through, so the keys and the first
    // answer row are the CLI's, not a second projection.
    let dir = scratch("profile-pair");
    let (document, profile) = profile_setup(&dir);
    let library = dir.join("library");
    fs::create_dir_all(&library).expect("library");
    let state = dir.join("state");

    let probe = TcpListener::bind("127.0.0.1:0").expect("free port");
    let bind = probe.local_addr().expect("addr").to_string();
    drop(probe);

    let started = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_BIN", env!("CARGO_BIN_EXE_rheo"))
        .env("RHEO_LEXICONS", root().join("training/lexicons"))
        .args(["serve", "start", "--bind", &bind, "--root"])
        .arg(&dir)
        .arg("--state-dir")
        .arg(&state)
        .arg("--log")
        .arg(dir.join("serve.log"))
        .args(["--reader", "book.txt", "--profile"])
        .arg(&profile)
        .stdin(Stdio::null())
        .output()
        .expect("serve start");
    assert!(
        started.status.success(),
        "start failed: {}{}",
        String::from_utf8_lossy(&started.stdout),
        String::from_utf8_lossy(&started.stderr)
    );

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut healthy = false;
    while Instant::now() < deadline {
        if TcpStream::connect(&bind).is_ok() {
            healthy = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    let (status, answer) = if healthy {
        post_json(
            &bind,
            "/v1/chat/completions",
            json!({
                "model": "rheo-llm",
                "response_format": {"type": "json_object"},
                "messages": [{"role": "user", "content": "who was possessed?"}]
            }),
        )
    } else {
        (0, Value::Null)
    };

    let stopped = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["serve", "stop", "--bind", &bind, "--state-dir"])
        .arg(&state)
        .status();
    let _ = stopped;

    let cli = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(root())
        .env("RHEO_LEXICONS", root().join("training/lexicons"))
        .arg("ask")
        .arg(&document)
        .arg("who was possessed?")
        .arg("--profile")
        .arg(&profile)
        .arg("--json")
        .output()
        .expect("profile ask");
    let cli_stdout = String::from_utf8_lossy(&cli.stdout);
    let cli: Value = serde_json::from_str(cli_stdout.trim())
        .unwrap_or_else(|_| panic!("not one profile envelope: {cli_stdout}"));
    let _ = fs::remove_dir_all(&dir);

    assert!(healthy, "the service did not start");
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or_else(|| panic!("no content: {answer}"));
    let service: Value =
        serde_json::from_str(content).unwrap_or_else(|_| panic!("not one envelope: {content}"));

    let mut expected = expected_keys();
    expected.push("policy_digest".to_string());
    expected.push("snapshot".to_string());
    expected.sort();
    assert_eq!(keys(&cli), expected, "{cli}");
    assert_eq!(keys(&service), keys(&cli), "service: {service}\ncli: {cli}");
    assert_eq!(
        service["rows"][0]["detail"], cli["rows"][0]["detail"],
        "service: {service}\ncli: {cli}"
    );
    assert_eq!(cli["status"], "ok", "{cli}");
    assert!(
        cli["rows"][0]["detail"]
            .as_str()
            .is_some_and(|detail| detail.starts_with("answer: Alia")),
        "{cli}"
    );
}

fn post_json(bind: &str, path: &str, body: Value) -> (u16, Value) {
    let mut stream = TcpStream::connect(bind).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("read timeout");
    let body = serde_json::to_vec(&body).expect("body");
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {bind}\r\nConnection: close\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    stream.write_all(request.as_bytes()).expect("write headers");
    stream.write_all(&body).expect("write body");
    let mut response = Vec::new();
    stream.read_to_end(&mut response).expect("read response");
    let text = String::from_utf8_lossy(&response);
    let (head, body) = text.split_once("\r\n\r\n").expect("http response");
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|status| status.parse().ok())
        .expect("status");
    let value = if body.trim().is_empty() {
        Value::Null
    } else {
        serde_json::from_str(body)
            .unwrap_or_else(|error| panic!("json response: {error}: {body:?}"))
    };
    (status, value)
}

/// 9.0: the CLI's front door and the service parse the same prompt into one
/// `rheo_effect::Request`. The target type and the cleaned question must match;
/// an email/unresolved mention stays prose, and a missing `@path` refuses.
#[test]
fn the_same_prompt_parses_to_the_same_request_on_the_cli_and_the_service() {
    let dir = scratch("request");
    let docs = dir.join("docs");
    fs::create_dir_all(&docs).expect("docs");
    let document = docs.join("a.md");
    fs::write(&document, "# A\n\nThe pump is off.\n").expect("doc");
    let prompt = format!("@{} what is x?", document.display());

    let cli = rheo_effect::Request::parse(std::slice::from_ref(&prompt)).expect("cli request");
    let service = rheo_serve::shared_request(&prompt).expect("service request");
    assert_eq!(cli, service);
    assert_eq!(cli.targets, vec![rheo_effect::Target::Document(document)]);
    assert_eq!(cli.question, "what is x?");
    assert_eq!(
        rheo_serve::shared_intent(&prompt),
        rheo_effect::Intent::Question
    );

    let prose = rheo_effect::Request::parse(&["@nobody what is x? mail a@b.com".to_string()])
        .expect("prose");
    assert!(prose.targets.is_empty());
    assert_eq!(prose.question, "@nobody what is x? mail a@b.com");

    let missing = rheo_effect::Request::parse(&["@rheo-missing-doc.md what is x?".to_string()]);
    assert!(matches!(missing, Err(rheo_effect::MissingTarget { .. })));

    let _ = fs::remove_dir_all(&dir);
}

/// Phase 10.2: the CLI and the service resolve the same spec, root, and action
/// for every decision-0202 example; an absent name refuses on both.
#[test]
fn the_cli_and_the_service_resolve_the_same_spec() {
    let dir = std::env::temp_dir().join(format!("rheo-spec-parity-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("docs")).expect("docs");
    fs::write(dir.join("docs/whitepaper.md"), "# Spec\n").expect("spec");
    for prompt in [
        "Using docs/whitepaper.md, suggest improvements to ./",
        "Does the code match whitepaper?",
        "What can I delete in the code that doesn't follow the whitepaper?",
        "Generate code for whitepaper",
        "Make a python script that calls llama.cpp Gemma-4-12B model to analyze an image contents.",
    ] {
        assert_eq!(
            rheo_effect::request::resolve_spec(prompt, &dir),
            rheo_serve::shared_spec(prompt, &dir),
            "{prompt}"
        );
    }
    assert!(matches!(
        rheo_serve::shared_spec("Does the code match missingdoc?", &dir),
        rheo_effect::request::SpecResolution::Refused {
            code: "spec_not_found",
            ..
        }
    ));
    let _ = fs::remove_dir_all(&dir);
}
