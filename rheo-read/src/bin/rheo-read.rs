//! `rheo-read`: offline candidate reader report.
//!
//! ```text
//! rheo-read --text hiley.txt --gold hiley-heldout.tsv \
//!           --wordnet training/lexicons/wordnet-3.1/dict \
//!           --verbnet training/lexicons/verbnet-3.3/verbnet3.3
//! ```

use rheo_read::cues;
use rheo_read::graph;
use rheo_read::index;
use rheo_read::patterns;
use rheo_read::query;
use rheo_read::reader::{Reader, evaluate, load_gold, seed_verbs};
use rheo_read::review;
use rheo_read::verbnet::VerbNet;
use rheo_read::wordnet::WordNet;
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("rheo-read: {message}");
            ExitCode::from(3)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut text = None;
    let mut gold = None;
    let mut wordnet = None;
    let mut verbnet = None;
    let mut seeds = None;
    let mut index_mode = false;
    let mut nlp_mode = false;
    let mut graph_mode = false;
    let mut ask_mode = false;
    let mut json_mode = false;
    let mut explain_mode = false;
    let mut question = None;
    let mut cache = None;
    let mut patterns_mode = false;
    let mut review_mode = false;
    let mut roster = None;
    let mut decisions = None;
    let mut verbs_file = None;
    let mut scenes = None;
    let mut out = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                print_help();
                return Ok(ExitCode::SUCCESS);
            }
            "--text" => {
                text = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--text` requires a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--gold" => {
                gold = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--gold` requires a TSV".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--wordnet" => {
                wordnet = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--wordnet` requires a directory".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--verbnet" => {
                verbnet = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--verbnet` requires a directory".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--index" => {
                index_mode = true;
                index += 1;
            }
            "--nlp" => {
                nlp_mode = true;
                index += 1;
            }
            "--graph" => {
                graph_mode = true;
                index += 1;
            }
            "--ask" => {
                ask_mode = true;
                index += 1;
            }
            "--json" => {
                json_mode = true;
                index += 1;
            }
            "--explain" => {
                explain_mode = true;
                index += 1;
            }
            "--question" => {
                question = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--question` requires text".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--cache" => {
                cache = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--cache` requires a directory".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--patterns" => {
                patterns_mode = true;
                index += 1;
            }
            "--review" => {
                review_mode = true;
                index += 1;
            }
            "--roster" => {
                roster = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--roster` requires a TSV".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--decisions" => {
                decisions = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--decisions` requires a TSV".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--verbs" => {
                verbs_file = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--verbs` requires a file".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--scenes" => {
                scenes = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--scenes` requires a TSV".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--seeds" => {
                seeds = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--seeds` requires a TSV".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--out" => {
                out = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--out` requires a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => return Err(format!("unexpected argument `{value}`; see --help")),
        }
    }
    if index_mode {
        let text = text.ok_or_else(|| "`--index` requires `--text`".to_string())?;
        let out = out.ok_or_else(|| "`--index` requires `--out`".to_string())?;
        let text = std::fs::read_to_string(&text).map_err(|error| format!("{text}: {error}"))?;
        let roster = match roster {
            Some(path) => Some(index::Roster::load(Path::new(&path))?),
            None => None,
        };
        let wordnet = match wordnet {
            Some(path) => Some(WordNet::load(Path::new(&path))?),
            None => None,
        };
        let report = if nlp_mode {
            index::build_nlp(&text, roster.as_ref(), wordnet.as_ref())
        } else {
            index::build_filtered(&text, roster.as_ref(), wordnet.as_ref())
        };
        report.write(Path::new(&out))?;
        println!("{} out={out}", report.summary());
        return Ok(ExitCode::SUCCESS);
    }
    if graph_mode {
        let text = text.ok_or_else(|| "`--graph` requires `--text`".to_string())?;
        let out = out.ok_or_else(|| "`--graph` requires `--out`".to_string())?;
        let wordnet = wordnet.ok_or_else(|| "`--graph` requires `--wordnet`".to_string())?;
        let text = std::fs::read_to_string(&text).map_err(|error| format!("{text}: {error}"))?;
        let roster = match roster {
            Some(path) => Some(index::Roster::load(Path::new(&path))?),
            None => None,
        };
        let wordnet = WordNet::load(Path::new(&wordnet))?;
        let report = if nlp_mode {
            index::build_nlp(&text, roster.as_ref(), Some(&wordnet))
        } else {
            index::build_filtered(&text, roster.as_ref(), Some(&wordnet))
        };
        report.write(Path::new(&out))?;
        let graph = graph::build(&text, &report, &wordnet);
        graph.write(Path::new(&out))?;
        println!("{} out={out}", report.summary());
        println!("{}", graph.summary());
        return Ok(ExitCode::SUCCESS);
    }
    if ask_mode {
        let text = text.ok_or_else(|| "`--ask` requires `--text`".to_string())?;
        let question = question.ok_or_else(|| "`--ask` requires `--question`".to_string())?;
        let wordnet = wordnet.ok_or_else(|| "`--ask` requires `--wordnet`".to_string())?;
        let text = std::fs::read_to_string(&text).map_err(|error| format!("{text}: {error}"))?;
        let roster_hash = roster.as_deref().map(fnv).unwrap_or(0);
        let nlp_hash = u64::from(nlp_mode);
        let cache_dir = cache
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var("HOME")
                    .ok()
                    .map(|home| std::path::PathBuf::from(home).join(".cache/rheo-llm/ask"))
            })
            .unwrap_or_else(|| std::env::temp_dir().join("rheo-llm-ask"));
        let document_hash = index::document_hash(&text);
        let question_hash = fnv(&question);
        let cache_path = cache_dir.join(format!(
            "{document_hash:016x}-{roster_hash:016x}-{nlp_hash}-index-v1-{question_hash:016x}.txt"
        ));
        if !json_mode && let Ok(answer) = std::fs::read_to_string(&cache_path) {
            if explain_mode {
                eprintln!("explain: answer cache {}", cache_path.display());
            }
            if json_mode {
                println!(
                    "{}",
                    serde_json::json!({
                        "question": question,
                        "status": if answer.starts_with("unknown:") { "unknown" } else { "answer" },
                        "answer": answer,
                        "document_hash": format!("{:016x}", document_hash),
                        "roster": roster_hash != 0,
                        "nlp": nlp_mode,
                        "cached": true,
                    })
                );
            } else {
                print!("{answer}");
            }
            return Ok(if answer.starts_with("unknown:") {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            });
        }
        let roster = match roster {
            Some(path) => Some(index::Roster::load(Path::new(&path))?),
            None => None,
        };
        let wordnet = WordNet::load(Path::new(&wordnet))?;
        let ledger_dir = cache_dir.join(format!(
            "ledger-{document_hash:016x}-{roster_hash:016x}-{nlp_hash}"
        ));
        let cached = match (
            index::IndexReport::load(&ledger_dir),
            graph::GraphReport::load(&ledger_dir),
        ) {
            (Ok(index), Ok(graph))
                if index.document_hash == document_hash && graph.document_hash == document_hash =>
            {
                Some((index, graph))
            }
            _ => None,
        };
        let (report, graph) = if let Some(cached) = cached {
            eprintln!("ledger: cached {}", ledger_dir.display());
            cached
        } else {
            let report = if nlp_mode {
                index::build_nlp(&text, roster.as_ref(), Some(&wordnet))
            } else {
                index::build_filtered(&text, roster.as_ref(), Some(&wordnet))
            };
            eprintln!("{}", report.summary());
            let graph = graph::build(&text, &report, &wordnet);
            eprintln!("{}", graph.summary());
            report.write(&ledger_dir)?;
            graph.write(&ledger_dir)?;
            (report, graph)
        };
        let reply = match query::reply(&question, &report, &graph, &wordnet) {
            Ok(reply) => reply,
            Err(message) => query::Reply::refused(&question, message),
        };
        let answer = reply.to_string();
        if !json_mode {
            if let Some(parent) = cache_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&cache_path, &answer);
        }
        if explain_mode {
            eprintln!("explain: {}", report.summary());
            eprintln!("explain: {}", graph.summary());
            eprintln!("explain: ledger={}", ledger_dir.display());
            eprintln!("explain: plan/proof is in the answer");
        }
        if json_mode {
            let mut fields = serde_json::json!({
                "question": question,
                "status": reply.verdict.status(),
                "answer": answer,
                "count": reply.verdict.count(),
                "notes": reply.notes,
                "document_hash": format!("{:016x}", document_hash),
                "roster": roster_hash != 0,
                "nlp": nlp_mode,
                "cached": false,
            });
            if let Some(value) = reply.value() {
                fields["value"] = serde_json::json!({
                    "expression": value.expression,
                    "num": value.fraction.num(),
                    "den": value.fraction.den(),
                });
            }
            if let Some((compare, limit, attested)) = reply.threshold() {
                fields["threshold"] = serde_json::json!({
                    "compare": compare.to_string(),
                    "limit": limit,
                    "holds": compare.holds(attested, limit),
                });
            }
            println!("{fields}");
        } else {
            print!("{answer}");
        }
        if reply.verdict.is_failure() {
            return Ok(ExitCode::from(1));
        }
        return Ok(ExitCode::SUCCESS);
    }
    if review_mode {
        let text = text.ok_or_else(|| "`--review` requires `--text`".to_string())?;
        let roster = roster.ok_or_else(|| "`--review` requires `--roster`".to_string())?;
        let out = out.ok_or_else(|| "`--review` requires `--out`".to_string())?;
        let wordnet = wordnet.ok_or_else(|| "`--review` requires `--wordnet`".to_string())?;
        let text = std::fs::read_to_string(&text).map_err(|error| format!("{text}: {error}"))?;
        let roster = review::roster(Path::new(&roster))?;
        let wordnet = WordNet::load(Path::new(&wordnet))?;
        let mut verbs = std::collections::BTreeSet::new();
        for seed in seed_verbs() {
            for form in cues::forms(seed) {
                verbs.insert(form);
            }
        }
        if let Some(verbs_file) = verbs_file {
            let input = std::fs::read_to_string(&verbs_file)
                .map_err(|error| format!("{verbs_file}: {error}"))?;
            for line in input.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                for form in cues::forms(line) {
                    verbs.insert(form);
                }
            }
        }
        let parses = patterns::parse_text(&text, &verbs);
        let proposals = review::propose(&parses, &wordnet, &roster);
        let decisions = match decisions {
            Some(path) => review::decisions(Path::new(&path))?,
            None => std::collections::BTreeMap::new(),
        };
        let rows = review::apply(&proposals, &decisions);
        let page_scene = match scenes {
            Some(path) => load_scenes(Path::new(&path))?,
            None => std::collections::BTreeMap::new(),
        };
        review::write_with_scenes(&rows, Path::new(&out), &page_scene)?;
        let (total, accepted, rejected, pending) = review::counts(&rows);
        let pages = review::coverage(&rows).len();
        println!(
            "review: proposals={total} accepted={accepted} rejected={rejected} pending={pending} pages={pages} out={out}"
        );
        return Ok(ExitCode::SUCCESS);
    }
    if patterns_mode {
        let text = text.ok_or_else(|| "`--patterns` requires `--text`".to_string())?;
        let text = std::fs::read_to_string(&text).map_err(|error| format!("{text}: {error}"))?;
        let mut verbs = std::collections::BTreeSet::new();
        for seed in seed_verbs() {
            for form in cues::forms(seed) {
                verbs.insert(form);
            }
        }
        if let Some(verbs_file) = verbs_file {
            let input = std::fs::read_to_string(&verbs_file)
                .map_err(|error| format!("{verbs_file}: {error}"))?;
            for line in input.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                for form in cues::forms(line) {
                    verbs.insert(form);
                }
            }
        }
        let parses = patterns::parse_text(&text, &verbs);
        let mut output = String::from(
            "# page	pattern	subject	verb	object	negative	sentence
",
        );
        for parse in &parses {
            output.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                parse.page,
                parse.pattern,
                parse.subject,
                parse.verb,
                parse.object,
                parse.negative,
                parse.sentence.replace(['\t', '\n'], " ")
            ));
        }
        if let Some(out) = out {
            std::fs::write(&out, output).map_err(|error| format!("{out}: {error}"))?;
        } else {
            print!("{output}");
        }
        println!("patterns: parses={}", parses.len());
        return Ok(ExitCode::SUCCESS);
    }
    let wordnet = wordnet.ok_or_else(|| "missing `--wordnet`".to_string())?;
    let verbnet = verbnet.ok_or_else(|| "missing `--verbnet`".to_string())?;
    if let Some(seeds) = seeds {
        let out = out.ok_or_else(|| "`--seeds` requires `--out`".to_string())?;
        let wordnet = WordNet::load(Path::new(&wordnet))?;
        let verbnet = VerbNet::load(Path::new(&verbnet))?;
        let seeds = cues::load_seeds(Path::new(&seeds))?;
        let cues = cues::expand(&seeds, &wordnet, &verbnet);
        cues::write(&cues, Path::new(&out))?;
        println!(
            "cues: relations={} seeds={} cues={}",
            cues.iter()
                .map(|cue| cue.relation.as_str())
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            seeds.len(),
            cues.len()
        );
        return Ok(ExitCode::SUCCESS);
    }
    let text = text.ok_or_else(|| "missing `--text`".to_string())?;
    let gold = gold.ok_or_else(|| "missing `--gold`".to_string())?;
    let gold = load_gold(Path::new(&gold))?;
    let wordnet = WordNet::load(Path::new(&wordnet))?;
    let verbnet = VerbNet::load(Path::new(&verbnet))?;
    let reader = Reader::new(wordnet, verbnet);
    let report = reader.read(&text);
    let metrics = evaluate(&report.candidates, &gold);
    println!(
        "hiley reader: pages={} sentences={} gold={} candidates={} recall={}/{} \
         candidate_matches={} candidate_precision={:.4} admitted_candidates={} \
         admitted_claims={} admission_precision={:.4} spans={}/{} span_coverage={:.4}",
        report.stats.pages,
        report.stats.sentences,
        metrics.gold,
        metrics.candidates,
        metrics.recall,
        metrics.gold,
        metrics.candidate_matches,
        metrics.candidate_precision,
        metrics.admitted_candidates,
        metrics.admitted,
        metrics.admission_precision,
        metrics.spans,
        metrics.admitted_candidates,
        metrics.span_coverage
    );
    println!(
        "wordnet: lemmas={} noun_synsets={} verb_synsets={} cues={}",
        reader.wordnet().lemmas,
        reader.wordnet().noun_synsets,
        reader.wordnet().verb_synsets,
        report.stats.wordnet_cues
    );
    println!(
        "verbnet: classes={} verbs={} cues={}",
        reader.verbnet().classes.len(),
        reader.verbnet().verbs,
        report.stats.verbnet_cues
    );
    println!(
        "sources: pattern={} wordnet={} verbnet={}",
        report.stats.pattern_candidates,
        report.stats.wordnet_candidates,
        report.stats.verbnet_candidates
    );
    if metrics.recall == metrics.gold
        && metrics.admission_precision == 1.0
        && metrics.span_coverage == 1.0
    {
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::from(1))
    }
}

fn fnv(text: &str) -> u64 {
    let mut hash = 1469598103934665603u64;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(1099511628211);
    }
    hash
}

fn load_scenes(path: &Path) -> Result<std::collections::BTreeMap<usize, (String, usize)>, String> {
    let input =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut out = std::collections::BTreeMap::new();
    for (index, raw) in input.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 4 {
            return Err(format!(
                "{}:{}: expected scene, order, start, end",
                path.display(),
                index + 1
            ));
        }
        let order: usize = fields[1]
            .parse()
            .map_err(|_| format!("{}:{}: invalid order", path.display(), index + 1))?;
        let start: usize = fields[2]
            .parse()
            .map_err(|_| format!("{}:{}: invalid start", path.display(), index + 1))?;
        let end: usize = fields[3]
            .parse()
            .map_err(|_| format!("{}:{}: invalid end", path.display(), index + 1))?;
        for page in start..=end {
            out.insert(page, (fields[0].to_string(), order));
        }
    }
    Ok(out)
}

fn print_help() {
    println!(
        "rheo-read — offline WordNet/VerbNet candidate reader\n\
         usage: rheo-read --text <file.txt> --gold <gold.tsv> \
         --wordnet <dir> --verbnet <dir>\n\
         or:    rheo-read --seeds <seeds.tsv> --out <cues.tsv> \
         --wordnet <dir> --verbnet <dir>\n\
         or:    rheo-read --index --text <file.txt> --out <dir> [--roster <characters.tsv>] \
         [--nlp]\n\
         or:    rheo-read --graph --text <file.txt> --out <dir> [--roster <characters.tsv>] \
         --wordnet <dir>\n\
         or:    rheo-read --ask --text <file.txt> --question \"<q>\" \
         [--roster <characters.tsv>] [--nlp] --wordnet <dir> [--cache <dir>] \
         [--json] [--explain]\n\
         or:    rheo-read --patterns --text <file.txt> [--out <patterns.tsv>] \
         [--verbs <file>]\n\
         or:    rheo-read --review --text <file.txt> --roster <characters.tsv> \
         --wordnet <dir> --out <dir> [--decisions <tsv>] [--verbs <file>] \
         [--scenes <scenes.tsv>]\n\
         prints candidate recall or writes cues, patterns, and review ledgers"
    );
}
