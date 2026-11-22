# 2026-11-22 — Should the two-tier proposer be default-on, and where is the gate boundary?

## Question

Should the structure proposer be **default-on (opt-out)** for general users, and
what must the proposer/gate boundary be for that to be lawful?

## Evidence

- The held-out 46-prompt gold is **31/46 (0.67), 0 false answers** (`0086`).
  The 15 misses are 6 evidence/definition selection, 3 identity/short name, 2
  morphology, 1 definition-term phrase, 2 possessive/relative definition, 1
  query slot. **The model parser alone fixes at most a handful; the evidence
  selector and identity are the larger wins.**
- The Dune clause gold is 30/30; the role gold is 0.96 exact; daily 25/25;
  agent 32/32 citations, 0 false confirmations. The deterministic path is exact
  on its own gold.
- The default path is model-free (`0069`); `rheo-read` is a separate binary that
  `ask` spawns. There is no parser dependency today.
- The certificate is `reader 1` with `config discovery|profile` and a text hash;
  `--rebuild` re-runs the profile/reader extraction. A proposer changes the
  facts, so it must be recorded.
- The parser options without ONNX: UDPipe (C++/`udpipe-rs`, code MIT, models
  CC BY-NC-SA 4.0, CoNLL-U), spaCy (Thinc, MIT), Stanza/SuPar/Trankit
  (PyTorch). UDPipe is the lowest-friction sidecar, but its models are not
  permissively licensed.
- **Model size and license (checked 2026-11-22).** UDPipe 1 UD 2.5 English
  models are roughly **8–19 MB** per language (the English EWT model is about
  15–16 MB; the full 61-language archive is about 1.1 GB). UDPipe 2 UD 2.17 is
  much heavier: the full archive is **8.82 GB** because the models use
  multilingual BERT/RobeCzech embeddings; the English model is tens of MB. Both
  UDPipe 1 and UDPipe 2 model files are **CC BY-NC-SA 4.0** (non-commercial,
  share-alike); the code license is separate. A CC BY-NC-SA model cannot be
  relicensed under this project’s MIT/Apache license.
- The evidence selector is a consumer now; a `Proposer` trait with no model
  implementation would be an abstraction without a consumer.

## Constraints

- One ledger, one complex; the gate is the only admission path.
- The model never supplies truth: every accepted clause has a span and a
  checkable proof.
- No ONNX.
- Multilingual is future; design it, do not implement it now.
- A default must not silently change answers; the certificate must reproduce.
- The base install must not become a hard model dependency.
- Every gate is measured; a missing model is a refusal of the proposal, not a
  failure of the answer path.

## Voices

### Carmack

Default-on is a distribution and latency decision, not a parser decision. The
smallest thing that ships is a **seam** (`Proposal` → gate) plus a **shadow
sidecar**: run the parser on the held-out gold, compare proposals, and only
promote when it wins. The command can be `auto` from day one — use the pinned
parser if it is installed and passed its manifest, otherwise the deterministic
path — because the fallback is exact. Do **not** make the model a hard
dependency in `cargo install`; the base install stays model-free. Cost: a
sidecar binary, 50–500 MB of weights, 10–100 ms/sentence CPU. Falsifier: the
model path changes no gate, or the fallback is slower/less exact.

### Hiley

The proposer is a representation of structure, a projection of the discourse
complex; the gate is the whole. Default-on is lawful only if the proposal enters
the **same** gate and the certificate records the parser. A model that answers
from its own representation is a second ontology. The evidence selector is the
first projection that needs the structure; the parser is not the truth. Falsifier:
the model path produces a fact the gate cannot derive from the source.

### Data

A default-on parser that returns a role without a span is confabulation. The gate
must reject it. A model that changes an answer on the same input is not
reproducible; pin the weight hash and greedy decoding. The certificate must
record `parser <name> <version> <hash>`; a rebuild with a different parser must
fail or be re-gated. A refusal is a valid result. Falsifier: a parser-proposed
fact has no source span, or a resealed certificate passes with a different
parser.

## Dialectic

**Agreement.** The gate and certificate are unchanged; the model is a proposer,
not an answer source; the deterministic path is the fallback; the parser hash is
recorded. The evidence selector is the first consumer; the parser follows.

**Disagreement.** Whether the model belongs in the base install. Carmack and
Data say no: the base install stays model-free; the full install is opt-out
(`--with-parser`). Hiley says the whole is the same complex, so the base can be
model-free while the full install is a lawful projection. The command-level
default is `auto` either way.

**What settles it.** The held-out gain, install size, p50/p95 latency, peak RSS,
and the certificate rebuild. If the parser does not move the held-out exact, it
is not load-bearing and is deleted.

## Critique

- The model parser alone does not reach 0.90; the evidence selector and identity
  gate do most of the work. A default-on parser without them would add cost for a
  partial gain.
- `auto` can surprise a user if the model is installed but not gated. The
  **gate manifest** (`parser.gate = passed`, keyed by model hash) prevents this.
- The default must not become a hidden second execution path. The `Proposal` type
  and the gate are the only path; the deterministic proposer implements the same
  interface.
- A model version change alters the proposal; the certificate must record it, and
  `--rebuild` must compare or fail.

## Decision

**Accept the two-tier architecture, with `auto` as the command-level default and
a deterministic fallback.** The base install stays model-free; the full install
(`scripts/install.sh --with-parser`) installs the pinned sidecar, weights, and a
gate manifest. `--no-model` forces the deterministic path.

The model path is used only when:

1. the pinned sidecar and weights are present;
2. the installed model hash matches the gate manifest;
3. the manifest says the held-out gate passed (exact ≥ 0.90, 0 false answers);
4. a certificate rebuild with the same parser matches.

Until the model passes (1)–(4), `auto` resolves to the deterministic proposer.
The first release therefore ships **no model** and behaves exactly as today; the
default-on behavior is a property of a full install, not a hard dependency.

**First code slice:** the evidence selector, hyphen normalization, identity gate,
and the definition/head-noun fixes (P1). They are deterministic, they fix the
largest residual classes, and they are the consumer that justifies the proposer
seam. The sidecar is P2.

**Multilingual:** planned only. The proposer interface is language-neutral; the
sidecar uses a UD model per language; the predicate schema and VerbNet are
English, so event/role answers need a per-language frame table later. No
implementation in this phase.

**Refinement (`2026-11-22-consensus-question-form.md`).** The deterministic
proposer enumerates the plausible `QuestionForm`s and answers only when their
answer sets agree; disagreement is `unknown`. The model is a tie-breaker for the
ambiguous set or a language without a pack, not the default. That is the safety
layer that makes a misparse abstain instead of answering.

## Tasks

- [ ] P1.1 Definition/evidence selector: rank copula/appositive passages, exclude
      TOC/index/headers, return the defining sentence first. Gate: the 46-prompt
      held-out exact rises above the 0.60 floor; no false answer.
- [ ] P1.2 Hyphen normalization: `self-light` / `self light`, `heat-assimilated`
      / `heat assimilated`; keep the original surface in the certificate.
- [ ] P1.3 Identity short-name gate with provenance; one-mention names return a
      labelled candidate mention, not a hard refusal; 0 false merges on the pair
      gold.
- [ ] P1.4 Reuse the clause rules in the definition path; head-noun slot for
      `Dzogpa Chenpo meditation` (head `meditation`).
- [ ] P2.0 `Proposal`/`Proposer` seam: tokens, spans, heads, dependencies,
      clauses; the deterministic proposer is the first implementation; no new
      dependency.
- [ ] P2.1 UDPipe sidecar prototype (no ONNX): CoNLL-U/JSON lines, pinned
      weights, shadow mode; measure proposal accuracy, held-out exact, p50/p95,
      peak RSS. Use the UDPipe 1 English UD 2.5 model (~15 MB, CC BY-NC-SA 4.0);
      download it into `training/parsers/` (git-ignored) with a pinned SHA-256,
      never commit it.
- [ ] P2.2 Gate manifest: `parser.gate = passed` keyed by model hash; `auto`
      resolves to the model only when it matches; `--no-model` forces
      deterministic.
- [ ] P2.3 Certificate `parser <name> <version> <hash>`; `--rebuild` re-runs the
      same parser and fails on a different one.
- [ ] P3 Multilingual plan: language module (tokenizer, function words, relative
      markers, auxiliaries, possessives, coordination), UD model per language,
      per-language predicate frames, 20-prompt gold. Plan only.

## Falsifier

- The evidence selector does not raise the held-out exact above the 0.60 floor,
  or a false answer appears.
- The parser sidecar changes no gate on the held-out or multilingual gold.
- A parser-proposed fact has no source span, or a resealed certificate passes
  with a different parser.
- The model path violates the latency/RSS budget on the reference machine.
- The `auto` default answers differently from the deterministic path on the same
  input without a recorded parser hash.

## Losers

- **A hard model dependency in the base install.** The base stays model-free;
  the full install is opt-out.
- **Default-on before the gate.** The model is `auto` only when installed and
  gated; a raw default would ship an unmeasured parser.
- **ONNX.** Excluded; native runtimes (UDPipe C++, Thinc, PyTorch) are enough.
- **A hand-rolled full parser.** Hand-roll the gate and language data; use the
  library for syntax.
- **A second ontology.** The model proposes structure; the gate admits facts.
- **Answering from the model directly.** No generated text, no model truth.

## Sources

- `docs/decisions/0086-heldout-generalization.md` — 31/46, 0 false; the residual
  classes and the parser/library table.
- `docs/decisions/0085-prompt-clause-rules.md` — the four rules and the trigger.
- `docs/decisions/0069-anno-removed.md` — the model-free default path.
- `docs/decisions/0083-reader-certificate.md`, `0084` — the certificate and
  `--rebuild`.
- `scripts/install.sh`, `Cargo.toml` — the install and dependency boundary.
- Parser/library landscape: Perplexity search, 2026-11-22 (UDPipe, spaCy,
  Stanza, SuPar, Trankit; licenses and CPU feasibility). Reproduce any claimed
  accuracy locally before adoption.
