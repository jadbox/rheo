# Training assets

Downloaded lexical resources for the **translator/schema stage**. The reasoner
is not trained; these resources supply candidate senses, frames, and verb
classes. The book's own definition and span still decide the schema predicate.

Nothing here is committed except this README and the example manifest. The R6
baseline uses the committed `corpora/lexicon/html5.lex` and
`tests/gold/html5-translator.gold`; these downloaded lexicons are candidate-sense
material for a later model translator, not reasoner training.

## Layout

```text
training/
  lexicons/       WordNet, Open English WordNet, VerbNet, FrameNet, SemLink
  books/          downloaded public-domain text, if any
  zim/            optional pointer to the heavy Kiwix ZIM
  synthetic/      generated fixtures (not committed)
  manifest.toml   local paths, sizes, hashes, dates (git-ignored)
```

## Download

```bash
scripts/fetch-training.sh
```

It downloads:

| Resource | Use | Size | License |
|---|---|---:|---|
| WordNet 3.1 | synsets, glosses, hypernyms/hyponyms, meronyms | ~16 MB | WordNet License |
| Open English WordNet | modern WordNet release; synset/gloss coverage | repo | CC BY 4.0 |
| Open English WordNet 2025 JSON | sense ids and glosses for the riddle experiment; 9.5 MB | `https://en-word.net/static/english-wordnet-2025-json.zip` | CC BY 4.0 |
| VerbNet 3.3 | verb classes, roles, alternations | ~0.3 MB | VerbNet license |

Manual downloads (registration or unstable URLs):

- **FrameNet 1.7** — register at <https://framenet.icsi.berkeley.edu/>; place the
  release under `training/lexicons/framenet`.
- **SemLink 2.0** — the VerbNet/FrameNet/PropBank/WordNet mapping; place under
  `training/lexicons/semlink`. Check the project's current license and URL.

Optional syntax/evaluation material:

- **Universal Dependencies** treebanks (CC BY-SA 4.0) for parser evaluation.
- **FraCaS**, **RuleTaker**, **ProofWriter**, **CLUTRR** as logical-reasoning
  evaluation sets, not reasoner training.
- **Kiwix `wikipedia_en_top_nopic`** for scale and translator robustness only.
  It is about 2.75 GB; keep it under
  `/mnt/storage/opencode/rheo-llm/zim` and point `training/zim/README.md` at it.
  Do not use it for the `<a>` demo.

## Local books

The three local PDFs are outside the repo. `scripts/prepare-books.sh` extracts
the HTML5 Pocket Reference cleanly into `corpora/text/`; a copy for training is
under `training/books/`. The other two are image scans; OCR them with
`scripts/ocr-books.sh` before use.

## What each resource is for

- **WordNet** gives candidate synonyms and senses. It does **not** define the
  book's relation. “Contains”, “includes”, and “embeds” are different relations
  in a content model; a synset is a hypothesis, not a proof.
- **FrameNet** gives frames and frame relations (Inheritance, Perspective_on,
  Subframe, Using). Use it to propose predicate/role mappings, not to overrule a
  book definition.
- **VerbNet** gives verb classes and role sets; use it for argument structure.
- **SemLink** aligns the resources; it is the bridge, not a truth source.
- **UD/CCG** is for syntax; the small translator model already has broad English.

## Rules

1. Do not train the reasoner on a dictionary. The reasoner has no weights.
2. Do not use embedding or string similarity as logical truth. A synonym is
   accepted only when the book's definition matches.
3. If the book does not define the relation, the translator refuses and the
   engine returns `Unknown` with the missing predicate.
4. Every emitted clause and definition cites a span.
5. Record the resource version, license, size, and retrieval date in
   `training/manifest.toml`.
6. Keep the tree out of git; prune unused releases.

## Manifest

Copy `manifest.example.toml` to `manifest.toml` and fill in the local paths,
sizes, hashes, and dates. `manifest.toml` is git-ignored.
