# Held-out run: `charmbracelet/glow` (Go)

Date: 2026-12-10. Target: `github.com/charmbracelet/glow` at `6ede681`,
cloned into `tmpagent/glow` (git-ignored). Go 1.27.4. The suite is green
before and after the run.

## The corpus

```
production Go   4,920 lines
test Go         1,526 lines
functions         217   (52 exported, 94 unexported, 71 methods)
surface           2 user commands (`glow`, `config`) + `man` (Hidden: true)
                  + cobra built-ins (`completion`, `help`) + 13 flags
```

The surface is the interaction grammar: the root `glow [SOURCE|DIR]`, the
`config` editor, the hidden `man` generator, and the flags. The interior is the
217-function body. A reference-reachability view would stop here; it cannot say
which interior function serves which promise.

## The defect: an inert config binding

`main.go:486` (before the repair):

```go
_ = viper.BindPFlag("debug", rootCmd.Flags().Lookup("debug"))
```

There is no `--debug` flag. The flag block at `main.go:468-479` defines
`pager`, `tui`, `style`, `width`, `all`, `line-numbers`, `preserve-new-lines`,
`images`, `image-max-rows`, `mouse`, `config` — not `debug`. `Lookup` returns
`nil`, `BindPFlag` returns an error, and the `_ =` discards it. The config key
`debug` therefore binds to nothing and is read nowhere (`log.go:38` enables
debug logging from the log file, not this key).

Why the usual tools miss it:

- the compiler sees a call to `BindPFlag`, not a nil lookup;
- `go vet` does not model Viper's argument;
- LSP sees a referenced identifier, not a promise with no realization;
- the `_ =` converts the error into silence.

Two citations: `main.go:486` (the binding) and `main.go:468-479` (the flag
block that lacks the target). The finding is `inert`: the key is declared in
the interior but no surface interaction can observe it.

## The oracle: red then green

`binding_test.go` (added to the clone):

```go
func TestEveryBoundConfigKeyResolvesToAFlag(t *testing.T) {
    src, _ := os.ReadFile("main.go")
    text := string(src)
    bind := regexp.MustCompile(`BindPFlag\("([^"]+)",\s*rootCmd\.(?:Persistent)?Flags\(\)\.Lookup\("([^"]+)"\)\)`)
    def := regexp.MustCompile(`(?:Bool|String|Uint|Int|Duration|Float64|StringSlice|IntSlice)VarP?\([^,]+,\s*"([^"]+)"`)
    defined := map[string]bool{"help": true, "version": true}
    for _, m := range def.FindAllStringSubmatch(text, -1) { defined[m[1]] = true }
    for _, m := range bind.FindAllStringSubmatch(text, -1) {
        if !defined[m[2]] { t.Errorf("config key %q binds to undefined flag %q", m[1], m[2]) }
    }
}
```

Red before the repair:

```
--- FAIL: TestEveryBoundConfigKeyResolvesToAFlag (0.00s)
    binding_test.go:28: config key "debug" binds to undefined flag "debug"
FAIL
```

Green after deleting the dead binding:

```
ok  charm.land/glow/v3  0.016s
ok  charm.land/glow/v3/ui  3.883s
ok  charm.land/glow/v3/utils  0.019s
```

The repair is one deletion:

```diff
- _ = viper.BindPFlag("debug", rootCmd.Flags().Lookup("debug"))
```

Zero regressions: the full `go test ./...` suite is green.

## Condensation: the gate is refused

The repair removes **1 line of 4,920 (0.02%)**, not 25%. The target is
canonical:

- **0** byte-identical function bodies (4,920 lines scanned);
- **0** unexported functions with no lexical reference;
- **0** duplicate commands or routes;
- the hidden `man` is explicitly marked `Hidden: true` — a maintained refusal,
  not a leak.

The 25–50% condensation gate is not met on a maintained real project. That is
the measured result: real projects are canonical, and the value of the run is
**healing**, not compression. A 25–50% core still needs a target with genuine
redundancy (authored, generated, or drifted), and the ledger must say so.

## Second stage: the autonomous linter

`crates/rheo-lint` is the first linter projection. It does not carry a
per-project test: it discovers the binding shape
(`BindPFlag("key", Flags().Lookup("target"))`), collects the **package's** flag
declarations, and resolves every key against them.

```
rheo-lint [--json] [--fix] [--tests] <dir>
```

Measured on real corpora:

| corpus | Go files | production findings | notes |
|---|---:|---:|---|
| `glow` original | 35 | **1** (`debug`) | the defect above |
| `glow` fixed | 35 | 0 | one deletion |
| Go module cache | 10,908 | 0 | 1 test fixture skipped |
| `goreleaser` | 415 | 0 | |
| `hugo` | 965 | 0 | |

The first false positive was Viper's own test
(`viper_test.go:1306` binds `testvalue` to `foobaz` to exercise the error path).
A test binding is a fixture, not a production promise; `_test.go` is skipped
unless `--tests` is set. That exclusion is now a pinned test.

`--fix` removes the dead binding line and the second run is clean. The repair
is a preview in the default linter mode; `--fix` applies it.

The autonomy is the extraction, not a hand-written test: the engine reads the
call shape, the declaration set, and the key/target relation from the source.
The next laws are `read-without-declaration` (a `Get*` key with no default,
flag, or binding), a dead flag (a defined option no effect reads), and route
bindings (`HandleFunc("/path", handler)` against the handler table).

## Third stage: the organ schema and the generated witness

On a fresh clone (`glow-autonomy`), `rheo-lint --organs` extracts every
`cobra.Command` and its **local** effects, infers the package's organ law — a
non-hidden command needs a witness — and exempts `man` (`Hidden: true`). It
reports the one gap:

```
config_cmd.go:32: unwitnessed-command: configCmd ("config") has no test
```

`--repair` then reads the command's local effect (`ensureConfigFile`), finds the
file-create shape (`os.Create(configFile)` + `WriteString(defaultConfig)`), reads
the extension contract from the body (`.yml`/`.yaml`), and writes
`witness_configCmd_test.go`:

```go
func TestConfigWitness(t *testing.T) {
    old := configFile
    configFile = filepath.Join(t.TempDir(), "witness.yml")
    defer func() { configFile = old }()
    if err := ensureConfigFile(); err != nil { t.Fatal(err) }
    data, err := os.ReadFile(configFile)
    if err != nil { t.Fatal(err) }
    if string(data) != defaultConfig { t.Fatalf("witness: %q", string(data)) }
}
```

Measured on the fresh clone:

```
rheo-lint --organs --repair   repaired configCmd: TestConfigWitness
go test -run TestConfigWitness .   ok
mutant f.WriteString("")           FAIL (witness: "")
restore                            ok
go test ./...                      ok
rheo-lint --organs                 exit 0
```

This is the morphogenic step: the whole's form (every non-hidden command has a
witness) is inferred from the organ table, and the missing part is synthesized
from the effect's own terms, not a hand-written test. The organ is the command
**and** its effect; the witness is the organ's immune system.

Boundaries: the template covers one effect shape (file create); the package
clause is hard-coded to `main` (the next adapter reads it); `--repair` writes but
does not spawn `go test` (the covering-scope run is the next gate).

## Fourth stage: the forwarder optimization

`--optimize` collapses a private one-line forwarder chain: a private function
whose body is `return callee(params...)` with its own parameters in order. It is
the Rust `reduce_forwarders` law projected onto Go.

Measured on `tmpagent/go-forwarder` (a chain `Total -> f0 -> … -> f5 -> x`):

```
6 forwarder(s) · lines 21 -> 9 · written     (57.1% shorter)
go test ./...                                 ok
mutant x: v * 2 -> v * 3                      FAIL (Total(3) = 9, want 6)
restore                                       ok
```

The surface `Total` and `main` are preserved; only the private chain is removed.
The blank separators are collapsed too, so the result is not a run of empty
lines. A preview over `hugo` (160,134 lines) and `goreleaser` (37,295) found
**0** forwarders: maintained Go is canonical, and the measured win is on an
overcomplex chain, not a typical repository.

## Fifth stage: config coherence and the two behavioral repairs

The first `all` contradiction was found by the whole's coherence: the written
default document says `all: false`, the comment says "show all files", and the
runtime default is `true`. The first run writes the document; every later run
reads it, so the TUI's file filter flips between runs. The repair names the
runtime default and aligns it with the document; the test parses the document
and compares it to the runtime default.

`--coherence` now makes that inference a law. On the original clone:

```
config-disagreement: `width` is `80` in the document (config_cmd.go:23) but `0` at runtime (main.go:494)
config-disagreement: `all` is `false` in the document (config_cmd.go:25) but `true` at runtime (main.go:495)
```

Two repairs, each red→green:

| key | document | runtime before | runtime after | test |
|---|---:|---:|---:|---|
| `all` | false | true | false | `TestDefaultConfigAgreesWithTheRuntimeAllDefault` |
| `width` | 80 | 0 | 80 | `TestDefaultConfigAgreesWithTheRuntimeWidthDefault` |

The document is the user-facing promise; the runtime default must match it. The
first test was red at `defaultConfig all=false, runtime default=true`; the
second at `defaultConfig width=80, runtime default=0`. Both are green after the
constant is named and aligned, and the full suite stays green.

## The perfection receipt

On the fresh `glow-autonomy` clone after the repairs and the generated witness:

```
rheo-lint                    0 findings
rheo-lint --organs           0 findings
rheo-lint --coherence        0 findings
rheo-lint --optimize         0 forwarders
go test ./...                ok (glow, ui, utils)
```

This is the first held-out project that passes every implemented law at once:
no inert binding, no unwitnessed command, no config contradiction, no redundant
forwarder, and a green suite. The claim is bounded to these laws; it is a
receipt, not a proof of general perfection.

## Sixth stage: the perfect driver

`--perfect` applies every law in order and refuses a red suite:

```
--fix                          (inert bindings)
--organs --repair              (generate a command witness)
--coherence --repair           (generate a config witness, red, rewrite, green)
--optimize --write             (collapse forwarder chains)
go test ./...
```

On a **fresh** held-out clone:

```
perfect: --fix
  1 inert binding(s) fixed
perfect: --organs --repair
  repaired configCmd: TestConfigWitness
perfect: --coherence --repair
  red before repair: the default document and runtime disagree
  repaired width: runtime 0 -> 80
  repaired all: runtime true -> false
  green after repair: the document and runtime agree
perfect: --optimize --write
  0 forwarder(s) · lines 4920 -> 4920
perfect: go test ./...
  ok (glow, ui, utils)
perfect: all laws applied; go test green   (exit 0)
```

A second run is idempotent: 0 fixes, 0 new witnesses, suite green. A fixture with
a failing test exits **2** (`go test red; refusing`), so a repair is never
published on a red suite.

## Seventh stage: HTTP routes and the Rust surface

### HTTP route organ

A route is method + path + handler + receiver + witness. `--routes` extracts
`r.Get`, `HandleFunc`, `Handle`, and the chi/gin/mux spellings, and reports a
route no test names. `--repair` writes a handler witness:

```go
func TestRoute1Witness(t *testing.T) {
    req := httptest.NewRequest("GET", "/", nil)
    rec := httptest.NewRecorder()
    rs := todosResource{}
    rs.List(rec, req)
    if rec.Code >= 500 { t.Fatalf("route GET /: %d", rec.Code) }
}
```

On the real `go-chi/chi` `_examples/todos-resource` (13 routes, no tests):

```
perfect: --routes --repair
  repaired 13 route witness(es) in .../route_witness_test.go
perfect: go test ./...
  ok  github.com/go-chi/chi/v5/_examples/todos-resource
perfect: all laws applied; go test green   (exit 0)
```

The witness calls the handler directly, so it proves the effect, not the
router's method/path dispatch. That is a stated boundary; the router witness is
the next route adapter.

### Second language: Rust

`--rust-cli` applies the surface promise law to a Rust CLI. On a fresh copy of
the `rheo` CLI source:

```
--rust-cli          hidden-command: clarify, doctor, update
--rust-cli --repair documented hidden commands ["clarify", "doctor", "update"]
cargo test          1 passed
--rust-cli          exit 0
```

`--perfect` detects `Cargo.toml`, runs `--rust-cli --repair`, then `cargo test`;
a red suite exits 2. The one-command receipt on the Rust fixture:

```
perfect: --rust-cli --repair
  repaired ... documented hidden commands ["clarify", "doctor", "update"]
perfect: cargo test
  test result: ok. 1 passed
perfect: rust surface clean; cargo test green   (exit 0)
```

The columns now span two languages and three real projects:

| project | language | findings | repairs | suite |
|---|---|---:|---:|---|
| `glow` | Go | 1 binding, 1 organ, 2 config | 4 (red→green) | go test green |
| `chi` HTTP example | Go | 13 unwitnessed routes | 13 witnesses | go test green |
| `rheo` CLI | Rust | 3 hidden commands | 1 help section | cargo test green |

## Eighth stage: router-level routes and a TypeScript project

The Go route witness now resolves `Route("/prefix", ...)` scopes and calls the
**router**, not the handler:

```go
rs := todosResource{}
rs.Routes().ServeHTTP(rec, req)
```

On the chi `todos-resource` example the nested paths are `/{id}/` and
`/{id}/sync`; the generated requests are `/1/` and `/1/sync`. 13 witnesses,
`go test` green.

`--ts-routes` is the same organ in TypeScript. It parses Hono/Express
`app.get('/path', ...)`, resolves `app.route('/book', book)` prefixes, and
writes a vitest witness:

```ts
import app from './index'
test('GET /book/', async () => {
  const res = await app.request('http://localhost/book/')
  expect(res.status).toBeGreaterThan(0)
  expect(res.status).toBeLessThan(600)
})
```

On the real `honojs/examples/basic` app (its own `vitest` suite):

```
--ts-routes             15 unwitnessed routes
--ts-routes --repair    repaired 15 ts route witness(es)
npm test                Test Files 2 passed, Tests 16 passed
--perfect               ts routes witnessed; npm test green  (exit 0)
```

The project's own suite is the gate; the generated tests run beside it. The
status assertion accepts a legitimate 5xx (`/error` and `/type-error` are
intentional), so the witness proves reachability, not non-stub behavior.

## Ninth stage: status promises and the real Rust crate

The TypeScript witness now infers the handler's promise:

- an explicit status (`404`, `500`, `302`, `401`, `201`) is asserted exactly;
- a normal handler asserts `2xx`/`3xx`;
- `501`/`not implemented`/`TODO` is a **stub**: the witness asserts `2xx`, so a
  stub fails;
- a `fetch(` effect is **stubbed** (`globalThis.fetch`), so the witness does not
  touch the network;
- `/auth/*` inherits the auth middleware's `401`.

On the real Hono app this found a behavioral defect: the app's `onError`
returned `500` for every error, so the basic-auth route answered `500` where its
witness expected `401`. The witness was red; the repair preserves the
`HTTPException` response:

```ts
if (err instanceof HTTPException) return err.getResponse()
```

Red→green: `GET /auth/*` 500 → 401; `npm test` **16 passed / 2 files**. A
temporary `/stub` returning `501` failed as designed:

```
FAIL src/route_witness.test.ts > GET /stub
AssertionError: expected 501 to be less than 400
```

The method is now part of the request (`POST`, `PUT`, `DELETE`), and a mounted
root (`app.route('/book', book)` + `book.get('/')`) resolves to `/book`, not
`/book/`.

### The real Rust crate

A clean worktree of the real `rheo-cli` crate at HEAD:

```
--rust-cli          hidden-command: clarify, doctor, update
--rust-cli --repair repaired ... documented hidden commands
                    ratchet: crates/rheo-cli/tests/surface.rs
cargo test --test surface
                    test result: ok. 1 passed
```

The covering surface test is the gate. The crate's full suite still has **2
pre-existing `write_gate` failures** unrelated to this repair; they are named,
not hidden.

## Tenth stage: effects beyond fetch

The TypeScript witness classifies the handler's effect and responds honestly:

| effect | witness |
|---|---|
| `fetch` | `globalThis.fetch` stubbed to a 200 `Response` |
| clock (`Date.now`, `new Date`, `performance.now`) | `vi.useFakeTimers()` + `setSystemTime(0)` |
| filesystem (`readFile`, `writeFile`, `node:fs`, ...) | **refused** by name; no fake witness |
| database (`db.`, `prisma.`, `knex(`, `pool.query`, ...) | **refused** by name; no fake witness |
| none | plain request, status promise |

On the effects fixture:

```
GET /clock  -> app [clock]
GET /files  -> app [filesystem refused]
GET /db     -> app [database refused]
repaired 1 ts route witness(es) ...
refused: route GET /files has filesystem effect; no generic stub
refused: route GET /db has database effect; no generic stub
(exit 1)
```

The clock witness uses fake timers; the fs/db routes are kept as named
refusals, not silently passed. The real Hono app still runs `--perfect` with
the `fetch` route stubbed and **16 tests passed**.

The Rust green-full-suite crate is **not** available in this workspace: the
`rheo-cli` suite has pre-existing `write_gate` failures at HEAD and at
`e0627154`, `3655387c` does not resolve the current `rheo-algebra` path, and the
contract-repair copy of `regex-automata` is incomplete for a full build. This
is a corpus/baseline blocker, not a tool refusal. The covering surface test
receipt remains green.

## Eleventh stage: the real Rust contract receipt

The complete `regex-automata` 0.4.18 source from the `rust-lang/regex` git tag
(the registry package omits its integration-test data) carries three genuine
doc/body defects:

```
contract-finding: nfa.rs:505 vs :545 (errors)
contract-finding: look.rs:899 vs :907 (panics)
contract-finding: look.rs:911 vs :919 (panics)
```

`start_pattern` returns `Option<StateID>` but its `# Errors` section claims it
"returns an error"; `is_start`/`is_end` never index the haystack, so their
`# Panics` sections are false.

`--rust-contracts --repair` removes the three sections, re-scanning after each
cut so a line shift cannot stale a citation:

```
repaired nfa.rs:505: removed false # Errors
repaired look.rs:899: removed false # Panics
repaired look.rs:906: removed false # Panics
3 false contract section(s) removed; 0 finding(s) remain
```

The full crate suite is green before and after:

```
running 204 tests   ok
running 60 tests    ok
running 460 tests   ok (458 passed, 2 ignored)
perfect: rust contracts clean; cargo test green   (exit 0)
```

The `--perfect` library branch detects `src/lib.rs` (no `src/main.rs`), repairs
the contracts, and gates on the crate's own full `cargo test`.

## Twelfth stage: the law inferred from the healthy instances

A fresh `glow` clone has twelve healthy `BindPFlag(key, Flags().Lookup(target))`
bindings whose target is a declared flag. The linter generalizes the healthy
instances with the engine's anti-unification:

```
inferred schema: (bind(?0, ?1), declared(?1))
```

The shared `?1` is the target: the law says every binding's target must be
declared. The one instance that does not match is the outlier:

```
outlier: bind("debug", "debug") missing declared("debug")   (exit 1)
```

The repair is **generated from the missing premise**, not a hard-coded rule:

```go
var debug bool
rootCmd.Flags().BoolVarP(&debug, "debug", "", false, "generated declaration for debug")
```

The binding still resolves; the re-scan is clean; the project's full suite is
green:

```
--infer-bindings          inferred schema ...; outlier ... (exit 1)
--infer-bindings --declare 1 declaration(s) synthesized
--infer-bindings          inferred schema ...; exit 0
go test ./...             ok (glow, ui, utils)
```

The `--fix` alternative removes the binding; `--declare` keeps the surface and
adds the missing organ part. The schema itself is the program's own form: it was
not written into the tool.

## Thirteenth stage: the shape itself, induced from the call sites

The extractor is no longer named. A call-site parser records each call's name,
raw arguments, first string literal and its position, whether an argument is an
address-of, its receiver, and its citation. Healthy pairs induce the shape.

On a fresh `glow` clone, without naming Viper:

```
inferred shape: reference Lookup#0 -> definitions
  BoolVarP#1, IntVar#1, StringVar#1, StringVarP#1, UintVarP#1 (10 healthy)
outlier: Lookup#0 "debug" (main.go:486)
```

The reference `Lookup#0` and the definition positions were learned from the
program; the tool was not told `BindPFlag` or `Lookup`. The repair is
synthesized from the induced definition template:

```go
var debug bool
rootCmd.Flags().BoolVarP(&debug, "debug", "", false, "generated from the induced shape")
```

The re-scan is 11 healthy and 0 outliers; the project's full suite is green:

```
go test ./...   ok (glow, ui, utils)
```

A new idiom is learned the same way: the fixture `config.Get("alpha")` +
`config.Set(&alpha, "alpha", false)` induces `reference Get#0 -> definitions
Set#1`, finds `missing`, and synthesizes `config.Set(&missing, "missing", ...)`.
The tool has never been told `Get` or `Set`.

A lower-support candidate (`Count#1 -> Fprint#1, Fprintf#1`, 5 healthy) is also
printed and has no outlier; it is a false candidate of the address+literal
definition heuristic. The top family is the law; the heuristic's false
candidates are a named boundary.

## Fourteenth stage: the definition beyond address-of, and the different-project attempt

The induced shape no longer requires an address-of argument. A definition is any
call with the key literal that does not contain the reference call and does not
sit on the binding's own line. The `config.Get`/`config.Set("alpha", false)`
fixture (no `&`) induces `Get#0 -> Set#0`; the outlier `missing` is repaired to
`config.Set("missing", false)`, and the re-scan is 0.

The real `glow` law is pinned so the same shape is checked before and after:

```
--shape=Lookup#0   reference Lookup#0 ... (10 healthy); outlier "debug"; exit 1
--declare          BoolVarP(&debug, ...) + var debug bool
--shape=Lookup#0   (11 healthy); exit 0
go test ./...      green
```

**The different real project did not deliver the required outlier.** On
`go-task/task` (a real Go CLI, full `go test ./...` green) the top shape was
`Outf#1 -> Split#1, WriteString#0` with five false outliers (`"%sn"`,
`"task: "`, ...); the `Lookup#0` family was not selected. The task lookups
(`color`, `taskfile`) are all defined, and the address-free definition
heuristic is not enough to prefer the real binding family over a formatting
method. The different-project genuine-outlier receipt remains **not met**.

## Fifteenth stage: the definition role, and the task attempt

The induction now requires a definition **role** and the **same receiver**:

- an address-of argument, or a flag-set receiver (`Flags().`, `FlagSet`), or a
  literal default after the key;
- and the definition's receiver tail must equal the reference's receiver tail
  (unless it is a flag receiver or an address-of).

This rejects formatting families that merely share a string:
`Outf#1 -> Split/WriteString`, `WriteString#0 -> ReplaceAll`, and
`Getenv#0 -> get` no longer outrank or survive. The stateless `glow` scan after
the repair is the **Lookup** family with 11 healthy and no outlier; the false
`Getenv` and `BindPFlag` outliers are gone.

The pinned law still gives the receipt:

```
--shape=Lookup#0  10 healthy; outlier "debug"; exit 1
--declare         BoolVarP(&debug, ...) + var debug bool
--shape=Lookup#0  11 healthy; exit 0
go test ./...     green
```

**The different real project still does not deliver.** On `go-task/task` the
role gate now rejects the formatting families, but the `Lookup#0` family is not
induced at all (`no induced shape`), even though its `color`/`taskfile` lookups
are defined by `pflag.BoolVarP`/`fs.StringVarP`. The task full suite is green;
the different-project genuine-outlier receipt remains open. The task parser's
receiver/position handling is the next bug, not a corpus defect.

## Sixteenth stage: the pflag receiver fix, and the task shape

The task failure was grouping: a `fs.Lookup("taskfile")` in
`internal/complete` and its `fs.StringVarP` in `internal/flags` were separate
directory groups. The induction now groups by the **nearest `go.mod` module**,
and the reference sort prefers the **fewest arguments** (a pure lookup) before
healthy support. The receiver role is still address/flag-set/default plus the
same receiver.

On the different real project `go-task/task`:

```
inferred shape: reference Lookup#0 -> definitions BoolVarP#1, StringVarP#1 (2 healthy)
go test ./...   green
```

The real `Lookup#0` family is now induced, and the false `Outf`/`WriteString`/
`ReplaceAll` families are rejected. The shape is a **precision** receipt: task's
`color`/`taskfile` lookups are both defined, so there is no genuine stale-lookup
outlier to repair.

The pinned `glow` law and the `Get`/`Set` fixture still pass:
`--shape=Lookup#0` 11 healthy/0 outliers, full `go test` green.

**Still open:** a different real project with a genuine stale lookup (a lookup
whose flag was removed or renamed) and a green suite; and an induced call-site
shape on a non-Go project. Task has no stale lookup; `goreleaser`'s `language`
is data-defined by `fang`, not a call-site definition.

## Seventeenth stage: the TypeScript route shape, and the stale-lookup search

The non-Go induced shape is the route/test pair. On a fresh
`honojs/examples/basic` (its existing test covers `/` only):

```
inferred ts shape: reference get#0 -> definitions request#0 (1 healthy)
outlier: GET /hello ... (15 routes)
```

The route organ repairs the outliers, and the induced shape re-reads the
generated requests:

```
--ts-routes --repair    15 route witnesses
--ts-infer-shape        reference get#0 -> definitions request#0 (16 healthy); exit 0
npm test                2 files, 16 tests passed
```

The shape is a **call-site relation** (`app.get` vs `app.request`) learned
from the healthy pair; a parameterized path (`/entry/:id`) is observed by its
prefix. It is a real TS project with its own vitest suite; the repair is the
generated witness, not a hard-coded test.

**The Go stale lookup is still not found.** `go-task/task`'s lookups are all
defined (precision), and `goreleaser`'s `language` is data-defined by `fang`,
not a call-site definition. No real Go CLI in the scanned corpus has a removed
or renamed flag lookup with a green suite. The different-project genuine-outlier
red→green remains open on both sides: Go needs a corpus with a stale lookup;
TypeScript now has the induced route shape and a real green suite.

## Eighteenth stage: the broader Go corpus, and a behavior-level Rust receipt

**The Go stale-lookup search found no stale literal lookup.** `cli/cli` has 19
`Lookup` sites; the literal family induces `Lookup#0 -> BoolP#0, BoolVar#1,
BoolVarP#1, GetBool#0, NilBoolFlag#2, StringEnumFlag#2, StringVarP#1` with
**12 healthy and 0 outliers**. Its `Lookup(flagName)` calls take a variable, so
the literal call-site law cannot see them (a named gap). `lazygit` and
`soft-serve` have no flag `Lookup`. The different-project Go genuine-outlier
red→green remains corpus-blocked.

**A non-doc, behavior-level Rust repair is now recorded.** `choose_action` was
rewritten from a sort plus first to a single argmin (commit `6806724e`):

```diff
-        candidates.sort_by_key(|(_, length)| *length);
-        if let Some((action, _)) = candidates.first() {
+        if let Some((action, _)) = candidates.iter().min_by_key(|(_, length)| *length) {
```

The covering test is `chooses_the_shortest_import_fix` (the shortest import is
`use std::fs;` over `use std::os::linux::fs;`). It is green on the rewritten
body; a seeded `max_by_key` mutant fails it:

```
cargo test -p rheo-cli --bin rheo chooses_the_shortest_import_fix
  ok 1 passed
mutant max_by_key
  FAILED: left "use std::os::linux::fs;" != right "use std::fs;"
restore
  ok 1 passed
```

This is a behavior-level rewrite with a live covering test, not a doc repair.
The full `rheo-cli` crate suite still has the pre-existing `write_gate` failures;
the covering bin scope is the gate.

## Nineteenth stage: the filesystem witness, and the stale-lookup corpus

**A filesystem effect is now witnessed, not refused.** When a TypeScript route
reads or writes a literal path, the witness creates a temp working directory,
writes a fixture file, runs the route, and restores the cwd:

```ts
const old = process.cwd()
const dir = mkdtempSync(join(tmpdir(), 'rheo-witness-'))
process.chdir(dir)
writeFileSync("x", "fixture")
try {
  const res = await app.request('http://localhost/files')
  expect(res.status).toBeGreaterThanOrEqual(200)
  expect(res.status).toBeLessThan(400)
} finally { process.chdir(old) }
```

On the effects fixture the `/files` route is now a **witness**; the `/db`
route remains a **named refusal** (a database needs a project-specific
fixture); the `/clock` route uses fake timers. Exit 1 is the database refusal.

**The stale-lookup search found none.** `cli/cli` 19 `Lookup` sites: the literal
family is 12 healthy / 0 outliers; its `Lookup(flagName)` calls are variables
(a named gap). `lazygit`, `soft-serve`, `gotify`, `miniflux`, `lazydocker` have
no flag `Lookup`. The real stale lookup remains `glow`'s `debug`, already
repaired.

**Still open:** a real Go CLI with a stale flag lookup and a green suite, and a
real project with a filesystem/database route (the filesystem witness is
demonstrated on the fixture; the Hono basic app has no file route).

## Twentieth stage: variable flag names, one key one flag, and the poutine receipt

**A flag name is its literal, even when the source spells a constant.** The
call-site reader resolves a file-level `const flagName = "attach"` (and a
single-assignment `var`) to its value; a name assigned twice is ambiguous and
is not resolved. On `cli/cli` the pinned `Lookup#0` family now includes
`StringArrayVar#1` from `attach`, with **13 healthy** references.

**The receiver root is not the law; the flag package is.** A `pflag.Lookup`
pairs with `flags.StringVarP` (a `*pflag.FlagSet` named `flags`), and one
package-level `pflag.Lookup` makes every literal in the family a flag lookup.
A `pprof.Lookup`, a `reflect.StructTag.Lookup`, and a `token.Lookup` are not
flag lookups. `pprof`/`runtime`/`reflect`/... roots and `test.*` literals are
excluded by name. Measured: `rclone`'s `stats` is now defined by
`flags.DurationP("stats", ...)`; its two remaining outliers
(`log-level`, `multi-thread-streams`) are registered by the configstruct data,
not a call site — a named boundary. `glow` remains **10 healthy + `debug`**;
`k6` 9/0, `helm` 4/0, `restic` 3/0, `docker-cli` 3/0, `cobra` 3/0.

A corpus sweep of 25 real Go CLIs (`glow`, `gh`, `task`, `rclone`, `restic`,
`k6`, `helm`, `cobra`, `docker-cli`, `fzf`, `gojq`, `hugo`, `gitleaks`,
`gosec`, `sqlc`, `node_exporter`, `hub`, `lazygit`, `soft-serve`, `yq`, ...)
found **no second genuine stale lookup**. The one real stale lookup remains
glow's `debug`. The different-project defect is instead a **binding** defect.

**`poutine`: one viper key, two commands.** `cmd/analyzeRepo.go:48` binds
`"token"` to `analyzeOrgCmd.Flags().Lookup("token")`, not the repo command's
own flag. When `GH_TOKEN` is set, viper's environment value beats the
unchanged org flag, so `poutine analyze_repo --token X` silently uses the
environment. `cmd/analyzeRepoStaleBranches.go:61` has the same shared key.

```
$ rheo-lint --bindings poutine
cross-command: .../cmd/analyzeRepo.go:48 binds analyzeOrgCmd.Flags(), but its file's command is analyzeRepoCmd
conflict: viper key "token" is bound to analyzeOrgCmd, analyzeRepoCmd, analyzeRepoStaleBranches
  ...analyzeOrg.go:63 analyzeOrgCmd -> flag "token"
  ...analyzeRepo.go:48 analyzeRepoCmd -> flag "token"
  ...analyzeRepoStaleBranches.go:61 analyzeRepoStaleBranches -> flag "token"
exit 1

$ rheo-lint --bindings --repair poutine
  repaired .../cmd/analyzeRepo.go:48 -> analyzeRepoCmd key "analyzeRepo.token"
  repaired .../cmd/analyzeRepoStaleBranches.go:61 -> analyzeRepoStaleBranches key "analyzeRepoStaleBranches.token"

$ rheo-lint --bindings poutine
bindings: every binding names its own command and one key one flag
exit 0
```

The repair retargets the receiver to the file's own command and qualifies the
duplicate key with the command name. It changes the three calls that name the
key (`BindPFlag`, `BindEnv`, `GetString`) and leaves the flag literal alone.

The covering test is `cmd/token_binding_test.go` (set `GH_TOKEN`, parse
`--token`, require the flag to win):

```
before:  analyze_repo token = ""            FAIL
after:   ok                                  PASS
mutant (receiver back to analyzeOrgCmd):
         analyze_repo token = "env-secret"  FAIL
restore: ok                                  PASS
go test ./...                                all packages ok
```

This is a real project, a real behavioral defect, a synthesized repair, a
mutant-killing covering test, and a green full suite.

## Twenty-first stage: the in-memory SQLite service witness

**A route that reads a database is witnessed against a real database.** The
TypeScript organ now detects a service entry (`serve(...)` or `.listen(...)`)
and the env names it reads (`STATE_DB`, `PORT`, `AUDIO_CACHE`). The witness
**spawns the real service** with `STATE_DB=:memory:`, a free `PORT`, and a temp
side directory, then probes its static `/api` GET routes. The app opens its own
`node:sqlite` database and creates its schema; there is no mock.

`c.get("user")` is a context read, not a route: a route path must start with
`/`. That removes the false `GET user -> c` witnesses the old reader produced.

The real project is `kilolonion/etymology-site`, a Hono TypeScript service
whose `src/db.ts` opens `DatabaseSync(STATE_DB)` and creates every table. Its
own gates are green:

```
npm run test:hide-ai    全部通过
npm run typecheck       clean
```

Red, before the witness:

```
--ts-routes src
src/main.ts:74: unwitnessed-ts-route: GET /api/auth -> app
```

The old generated witness imported `./main` and called `app.request`; `main.ts`
exports no app and starts a server, so it failed. The service witness:

```js
const env = { ...process.env, PORT: String(port), STATE_DB: ':memory:',
              AUDIO_CACHE: join(dir, 'AUDIO_CACHE') }
const child = spawn(process.execPath, ['--disable-warning=ExperimentalWarning', './main.ts'], {
  cwd: here, env, stdio: ['ignore', 'pipe', 'pipe'],
})
...
test('GET /api/auth', async () => {
  const res = await probe('/api/auth')
  assert.ok(res.status < 500, `status ${res.status}\n${log}`)
})
```

Measured:

```
--ts-routes --repair   repaired service witness in src/route_witness.test.mjs
node --test src/route_witness.test.mjs
  ✔ GET /api/auth (244ms)   1 pass, 0 fail
--ts-routes            no /api/auth gap
npm run test:hide-ai   全部通过
npm run typecheck      clean
```

A native fixture (`tests/fixtures/ts-db-service/app.mjs`, `node:sqlite`,
`STATE_DB`) pins the law: `--ts-routes` reports `GET /api/notes`, `--repair`
writes the in-memory witness, and the test **runs** `node --test` on it.
Boundary: only static `/api` GET routes are witnessed; a parameterized route
and a mounted sub-route are reported by name, not faked.

## Twenty-second stage: the seeded witness and a synthesized route

**A parameterized route is witnessed after seeding its real database.** The
`--ts-witness=<spec.json>` compiler turns a small spec into a `node:test` file:
it boots the project's own harness, creates the parent via its POST route,
captures the id, creates the child, then requests the parameterized route and
asserts the payload. It can also synthesize a missing route from the spec.

The second real service is `selfdash` (Fastify + `node:sqlite`, `startServer`
spawns the real app against a temp `DATA_DIR`). Baseline: **376 tests pass**.

Red, without the seed (a fresh page has no tiles):

```
--ts-witness=spec-noseed.json
node --test test/api/route_witness.noseed.test.mjs
  fail 1   (length 0 !== 1)
```

Red, the missing route:

```
--ts-witness=spec-cases.json          # seeded cases, no route
node --test test/api/route_witness.seed.test.mjs
  ✔ GET /api/pages/:pageId/tiles
  ✖ GET /api/pages/:pageId/tile-count   404 !== 200
```

The spec names the route and the seed chain:

```json
"route": { "file": "src/routes/tileCount.js", "register": "src/server.js",
           "register_after": "app.register(tilesRoutes);",
           "method": "get", "path": "/api/pages/:pageId/tile-count",
           "kind": "count", "table": "tiles", "where": "page_id",
           "param": "pageId", "field": "count" },
"cases": [{ "request": "/api/pages/{page}/tiles",
            "seed": [{"method":"POST","path":"/api/pages","body":{"name":"rheo"},"capture":"page"},
                     {"method":"POST","path":"/api/pages/{page}/tiles","body":{"type":"link","url":"https://example.com"}}],
            "expect": {"status":200,"length":1,"first":{"type":"link"}} }, ...]
```

The compiler writes the route plugin, registers it, and writes the witness:

```js
const seed0 = await s.request(`/api/pages`, { method: 'POST', body: {"name":"rheo"} })
const page = seed0.body.id
const seed1 = await s.request(`/api/pages/${page}/tiles`, { method: 'POST', body: {"type":"link","url":"https://example.com"} })
const res = await s.request(`/api/pages/${page}/tile-count`)
assert.equal(res.status, 200)
assert.equal(res.body.count, 1)
```

Green:

```
✔ GET /api/pages/:pageId/tiles
✔ GET /api/pages/:pageId/tile-count
npm test   378 tests, 378 pass, 0 fail
```

The witness lives in `test/api/`, so the project's own `npm test` runs it. The
route synthesis is idempotent (one import and one registration). A native
fixture (`tests/fixtures/ts-witness/`) pins the compiler: the seeded capture,
the `${page}` interpolation, the payload assertions, the route SQL, and the
idempotent registration. Boundary: `kind` is `count` or `list` over one table;
the seed is stated, not inferred; it is not general prose-to-code.

## Twenty-third stage: prose to a route, and a measured argmax

**A prose clause synthesizes a route the project does not have.** The clause

```
GET /api/pages/:pageId/latest-tile returns the most recent tile on the page
```

is parsed into a method, a path, an operation (`most recent`), an entity
(`tile`), and an owner (`page`). The compiler writes
`src/routes/latestTile.js`:

```js
app.get('/api/pages/:pageId/latest-tile', async (req) => {
  const pageId = Number(req.params.pageId)
  return app.db.prepare('SELECT * FROM tiles WHERE page_id = ? ORDER BY position DESC, id DESC LIMIT 1').get(pageId)
})
```

registers it, and writes a seeded witness: create a page, create tile A, create
tile B, request the route, assert `title === "B"`. On `selfdash`:

```
✔ GET /api/pages/:pageId/latest-tile (prose)   1 pass
```

This is prose-driven and an ordered operation, not a JSON `count`/`list` spec.
The grammar is still bounded: it knows `latest|newest|oldest|earliest` and
`number of`, one entity, and one owner; an unstated operation refuses.

**The argmax law on a real body.** `src/lib/hostStats.js` selected the busiest
interface with

```js
Object.entries(ifaces).sort((a, b) => b[1].rx + b[1].tx - a[1].rx - a[1].tx)[0]?.[0]
```

The engine's `sort_then_first` identity is `first(sort_by(xs, k)) =
argmin(xs, k)`; the same law applied to JS is one pass:

```js
export function busiestInterface(ifaces) {
  let best = null;
  let bestScore = -Infinity;
  for (const [name, { rx, tx }] of Object.entries(ifaces)) {
    const score = rx + tx;
    if (score > bestScore) { best = name; bestScore = score; }
  }
  return best;
}
```

The covering test `test/unit/busiestInterface.test.mjs` asserts the max, the
first on a tie, and the empty map. A seeded mutant (`>` -> `>=`) fails:

```
✖ actual: 'b'   expected: 'a'
restore: pass
```

Measured on the real body (100 runs at 1k/10k, 20 at 100k):

```
1000   0.228 ms -> 0.088 ms
10000  3.600 ms -> 1.442 ms
100000 58.530 ms -> 20.956 ms
```

Full project suite:

```
npm test   380 tests, 380 pass, 0 fail
```

## Twenty-fourth stage: the certified argmin on a real body

**The engine proves and applies the law, not a hand rewrite.** The public
`sort_by_key` corpus (691 files) has no adjacent `.first()` for the canonical
pure-field key; `cockpit`'s `find_matching_account_id` has the adjacent site
with a pure tuple key:

```rust
let mut sorted = email_matches;
sorted.sort_by_key(|acc| (acc.disabled, std::cmp::Reverse(acc.last_used)));
if let Some(best) = sorted.first() { return Ok(Some(best.id.clone())); }
```

The guard `pure_key` rejected the tuple; it now accepts a tuple of field paths,
optionally wrapped in `Reverse`, because a tuple of pure terms is pure. A unit
test pins it; a call or an operator is still refused.

`rheo ask ... "simplify"` proposes exactly one certified rewrite there and
prints the certificate:

```
certificate: find_matching_account_id: egraph sorted sort_by
  |acc| (acc.disabled, std::cmp::Reverse(acc.last_used));
  proof 1, grid 121; "argmin"($"sorted", lit:"|acc| (...)")

-        sorted.sort_by_key(|acc| (acc.disabled, std::cmp::Reverse(acc.last_used)));
-        if let Some(best) = sorted.first() {
+        if let Some(best) = sorted
+            .iter()
+            .min_by_key(|acc| (acc.disabled, std::cmp::Reverse(acc.last_used)))
+        {
```

The covering test `find_matching_account_id_prefers_the_enabled_newest_account`
creates three same-email accounts (old enabled, newest enabled, disabled) and
asserts the newest enabled id. Full `cockpit-core` suite:

```
cargo test -p cockpit-core --no-default-features --lib
  77 passed, 0 failed
```

A seeded mutant (`min_by_key` -> `max_by_key`) dies:

```
left: Some("disabled")   right: Some("newest")
restore: 1 passed
```

The Pareto, on the site's shape (200 reps at 1k/10k, 20 at 100k):

```
1000   0.023 ms -> 0.017 ms
10000  0.186 ms -> 0.077 ms
100000 2.500 ms -> 0.788 ms
```

## Twenty-fifth stage: the held-out test — the claim is not earned

The decisive experiment was run on two fresh clones, no project edits:

- TS: `kilolonion/etymology-site` (Hono + `node:sqlite`), `test:hide-ai`
  passes, `tsc` clean.
- Go: `charmbracelet/glow`, `go test ./...` green.

**Step 1, the surface map — refused.** The project report reads **0 bodies, 0
operations** for the TS service and for the Go CLI:

```
project: .../etymology-site/backend
guide: none (no README.md or whitepaper.md)
crawl: 1 members, 0 entry points, 22 files
bodies: 0 accepted, 0 operations (0.00%)
laws: 0 guide anchors, 0 checked operations
```

```
project: .../glow
guide: README.md
crawl: 1 members, 0 entry points, 36 files
bodies: 0 accepted, 0 operations (0.00%)
cli surface 3 documented · 0 implemented · 3 missing (100.00%)
  missing flag: --help / --images / --image-max-rows
```

The Go ledger is **false**: the flags are implemented at `main.go:476-477`
(`BoolVarP(&images, "images", ...)`, `IntVar(&imageMaxRows, "image-max-rows",
...)`). The surface probe reads no Go implementation, so its contradiction is
an artifact.

The TS `receipt --assess` path **can** read the service: 117 functions, 117
explained, 0 refused — but the project report does not use that reader.

**Step 2, discover a defect with two citations — refused.** The TS route organ
reports 30+ unwitnessed routes; that is a test gap, not a contradiction. The
only contradiction the report produces is the false Go CLI one. No two-citation
defect outside the existing table was found.

**Step 3, repair — not reached.**

**Step 4, condense the interior by >25% with every cut proved — refused.**
`receipt --assess src/db.ts --core` gives **46,816 -> 14,540 chars (68.9%)**,
but it is labelled `lossy`: a contract/mechanism **spec**, not a cut ledger.
The prose span cut is the only proved cut; there is no code cut law.

**Step 5, the ledger:**

| class | TS etymology | Go glow |
|---|---|---|
| coherent | 30+ routes, 117 TS functions explained | README, 3 documented flags |
| gap | report 0 bodies, guide none, 30+ route tests missing | report 0 bodies, 0 implementations |
| hidden | none (no docs↔code map) | none |
| contradicted | none | **false**: 3 real flags reported missing |
| inert | none | none |
| duplicate | none | none |
| refused | proved >25% code cut, docs contradiction law | Go code reader, CLI implementation reader |

**Step 6, second domain — the same refusal.** Go has no code surface in the
report; the CLI probe is false. The capability does not transfer.

**Named missing premises (the next laws):**

1. One project code reader: the `receipt --assess` TS reader must feed
   `report`/`condense`; today the assess path reads 117 functions and the
   crawl reads 0.
2. A Go implementation reader for the CLI surface: read
   `Flags().BoolVarP/IntVar` and `viper.BindPFlag`, so the 3 documented flags
   have realizations and the contradiction is two-citation.
3. A proof-carrying code cut law: the core is a lossy spec; a >25% interior cut
   needs a per-cut proof and a green suite (the prose span cut is the model).
4. A docs-claim ↔ realization contradiction law for a service: the README
   promises `/api` and `/api/mcp`; the route table realizes them; no law compares
   the two with two citations.

The claim is not earned. The refusal, and these four premises, are the honest
result.

## Twenty-sixth stage: the TS crawl reads the held-out service

The held-out report read 0 bodies because the project census was the Rust
adapter's. The TS adapter now exposes its per-function bodies
(`rheo_ts::census::function_bodies`), and the host maps each to the same
`BodyFact` with the engine's operation and lowered core. One project census,
two language readers.

On the fresh `etymology-site` backend (was 0):

```
bodies: 514 accepted, 26 operations (5.05%), 24 distinct, 0 fusion sites
duplicates: 6 groups, 8 redundant
  ./src/mail.ts:primary, ./src/paper.ts:primary, ./src/recommend.ts:primary
  ./src/daily.ts:daysBetween, ./src/paper.ts:daysBetween, ./src/recommend.ts:daysBetween
  ./src/mail.ts:minutes, ./src/push.ts:minutes
  ./src/mcp.ts:mcp.delete("/"), ./src/mcp.ts:mcp.get("/")
  ./src/admin-entries.ts:body, ./src/main.ts:body
  ./src/auth.ts:sha256, ./src/mcp.ts:sha256
```

These are **two-citation findings**. Five are refused:

```
refused: duplicate ... daysBetween ...: a quoted expression, not an operation
```

The refusal is the missing law: the duplicate cutter needs an operation body;
a byte-identical quoted expression is refused. The trio is a real duplicate,
so it was cut by hand into `src/dates.ts`; the project gates stayed green:

```
npm run typecheck      clean
npm run test:hide-ai   全部通过
bodies: 512 accepted   (was 514: three copies -> one helper)
duplicates: 5 groups, 6 redundant   (the daysBetween citations are gone)
```

The `minutes` group is a **false positive**: `mail.ts` has a local const
`minutes` (a number) and `push.ts` a function `minutes(hm)`. The duplicate key
must be the body, not the name.

Remaining surface gaps: `guide: none` (the README is at the repo root, not the
backend) and `0 entry points` (`main.ts` is not counted; the counter is
Rust-only). The next laws:

1. A quoted-expression duplicate cut: byte-identical bodies consolidate to one
   helper with a two-citation receipt and a green suite.
2. The duplicate key must include the body text; a same-name local is not a
   duplicate.
3. The guide locator climbs one level from a member to the repo root.
4. The entry-point count recognises `main.ts`/`index.ts`/`app.ts`.

## Twenty-seventh stage: the quoted-duplicate cut and the Go body census

**A byte-identical quoted duplicate is cut to one module.** The new linter mode
`--ts-cut-duplicate=NAME [--write] <dir>` extracts the top-level definitions
(arrow and function spellings), normalizes the body, and refuses unless every
member has the same params and body. On a fresh `etymology-site` backend:

```
$ rheo-lint --ts-cut-duplicate=daysBetween --write .
duplicate daysBetween: ./src/recommend.ts:50, ./src/daily.ts:131, ./src/paper.ts:35
  -> ./src/daysBetween.ts

export function daysBetween(a: string, b: string) {
  return Math.round((Date.parse(b) - Date.parse(a)) / 86_400_000);
}

npm run typecheck      clean
npm run test:hide-ai   全部通过
report: 512 accepted (was 514), dup groups 6 -> 5; the trio's citations are gone.
```

The body-inclusive check confirms the `minutes` group is a **real** duplicate
(`mail.ts:588` and `push.ts:43` hold the same `minutes(hm)` helper), not the
false positive the earlier ledger guessed. A differing-body fixture is refused
by the new test; the `mcp.delete/get` group remains a parser artifact.

The cut lives in the TS surface adapter, not the reasoner's duplicate graph:
the graph still refuses the quote group. Moving the cut into the engine with a
two-citation receipt is the next law.

**The Go surface now reads bodies.** The project census walks `.go`, extracts
every `func` declaration, and records a named non-operation (`go body`). On the
fresh `glow` clone:

```
bodies: 167 accepted, 0 operations (0.00%), 0 distinct
cli surface 3 documented · 0 implemented · 3 missing
```

The bodies gap is closed; the operation reader and the CLI implementation
reader are not: the same three real flags (`--images`, `--image-max-rows`,
`--help`) are still reported missing.

The ledger after this stage:

| class | TS etymology | Go glow |
|---|---|---|
| coherent | 512 bodies, 26 ops, 5 duplicate groups | 167 bodies |
| gap | guide none, 0 entry points | 0 operations, CLI implementation reader |
| duplicate | 5 groups; the daysBetween trio cut | none |
| refused | reasoner quote-group cut | Go operations |

## Twenty-eighth stage: the Go CLI surface resolves

The surface ledger read only Rust sources, so every Go flag was missing. The
host now reads `.go` and resolves a documented `--flag` to its declaration:

- `Flags().BoolVarP(&images, "images", …)`, `IntVar(&imageMaxRows,
  "image-max-rows", …)`: the first string after the `Flags()` call;
- `viper.BindPFlag("key", … Flags().Lookup("flag"))`: the `Lookup` literal;
- `--help` when the CLI uses `cobra.` or `pflag.` (a built-in).

On the fresh `glow` clone the false contradiction is gone:

```
bodies: 167 accepted, 0 operations (0.00%), 0 distinct
cli surface 3 documented · 3 implemented · 0 missing (0.00%)
```

The native test `crates/rheo-host/tests/surface.rs` pins it: a Go fixture with
`BoolVarP`/`IntVar`/`cobra` resolves 3/3 and no missing flag.

The held-out six-step rerun:

| class | TS etymology | Go glow |
|---|---|---|
| coherent | 512 bodies, 26 ops, 5 duplicate groups | 167 bodies, 3/3 flags |
| gap | guide none, 0 entry points | 0 operations |
| hidden | none | none |
| contradicted | none | none (the 3 flags resolve) |
| inert | none | none |
| duplicate | 5; `daysBetween` cut, `minutes` real | none |
| refused | the >25% proved cut; the reasoner quote cut | Go operations; the >25% cut |

The two remaining refusals are the named next laws:

1. **A Go operation reader**: the census counts 167 bodies but classifies none;
   the engine has no Go lowering. A text heuristic is a guess, so it is refused.
2. **A proof-carrying >25% code cut**: the `--core` projection is a labelled
   lossy spec (68.9% on `db.ts`), not a cut ledger with per-cut proofs.

## Twenty-ninth stage: the Go AST lens reads operations

The Go census counted bodies but classified none. The new `rheo-go` adapter is
the AST lens for the accumulator loop, the same shape as the TS/Python lenses:

```go
func DisplayWidth(s string) int {
    width := 0
    for _, r := range s {
        width += displayRuneWidth(r)
    }
    return width
}
```

is the engine's `Reduce` with a mapped transform `(r, displayRuneWidth(r))`.
A plain `width += r` is a sum with no map; `n++` is a count; `*=` is a product.
The census parses each file once (`rheo_go::core_ast::bodies`) and maps the
accepted body to the same `BodyFact` as Rust and TS.

On the fresh `restic` clone (the project's own `go test ./internal/ui` green):

```
bodies: 2092 accepted, 2 operations (0.09%), 2 distinct, 0 fusion sites
```

The first Go operation is `internal/ui/format.go:DisplayWidth`, covered by
`internal/ui/format_test.go` (`go test ./internal/ui` ok). The lens is narrow:
exactly three statements (init, one range loop, return); a body with more
statements, a build map, or a non-accumulator loop is a named non-operation.

The held-out ledger:

| class | TS etymology | Go restic |
|---|---|---|
| coherent | 512 bodies, 26 ops | 2092 bodies, 2 ops |
| gap | guide none, 0 entry points | 2090 non-operation bodies |
| duplicate | 5 groups; `daysBetween` cut | none |
| refused | the >25% proved cut | the >25% proved cut; the wide Go lens |

The **proof-carrying >25% code cut** is still refused: `--core` is a labelled
lossy spec, not a cut ledger with per-cut proofs. The next law is unchanged.

## Thirtieth stage: a proof-carrying duplicate cut with a suite gate

The quoted-duplicate cut now carries the per-cut proof and a green-suite gate,
the prose span cut as the model:

- the **proof** is the normalized body digest (`fnv1a`), equal across every
  member; a different body refuses;
- the **interior** is measured: N duplicate definitions -> one helper;
- the **suite** runs before and after; a red baseline refuses before writing,
  and a red after restores the originals.

On a fresh `etymology-site` clone, the red gate first:

```
$ rheo-lint --ts-cut-duplicate=daysBetween --write --suite=false .
refused: suite red: false
(no shared file; both members unchanged)
```

Then the real cut, with the project's own gates:

```
$ rheo-lint --ts-cut-duplicate=daysBetween --write \
    --suite="npm run typecheck && npm run test:hide-ai" .
duplicate daysBetween: ./src/recommend.ts:50 (3 lines, 121 chars),
  ./src/daily.ts:131 (1 line, 103 chars), ./src/paper.ts:35 (1 line, 103 chars)
  -> ./src/daysBetween.ts
proof: body 4c95605a67030a3e equal across 3 definitions
interior: 3 copies -> 1 helper (66.6% fewer duplicate definitions)
suite before: npm run typecheck && npm run test:hide-ai green
suite after: npm run typecheck && npm run test:hide-ai green
wrote ./src/daysBetween.ts

report: 512 accepted (was 514), duplicate groups 6 -> 5; the trio is gone.
```

**The measured cut is the duplicate interior: 3 copies -> 1 (66.6% fewer
definitions), every cut proved by the equal digest, the suite green before and
after.** The **file bytes** do not fall by 25%: the three definitions are 327
chars, the helper and the three imports replace them, so the file-level >25%
cut is not claimed. The interior reading is met; the file reading is refused.

The held-out six-step rerun:

| class | TS etymology | Go restic |
|---|---|---|
| coherent | 512 bodies, 26 ops | 2092 bodies, 2 ops |
| gap | guide none, 0 entry points | 2090 non-operation bodies |
| duplicate | 5 groups; `daysBetween` cut, proof + suite | none |
| refused | the file-level >25% cut | the file-level >25% cut |

The next law is a **file-level** >25% code cut: a redundant body proved by a
reference/entailment relation, not another duplicate. No held-out project
provided one.

## Thirty-first stage: the dead-file law, and the file-level cut that refuses

The file-level >25% cut needs a body proved dead. The new linter mode
`--ts-cut-dead=PATH [--write] [--suite=CMD]` builds the import census over
every source/test/web file, refuses if any file imports the target, and gates
the removal on the suite:

```
$ rheo-lint --ts-cut-dead=src/shared/containerUpdates.js .
refused: still imported by ./test/unit/shared.containerUpdates.test.mjs:10,
  ./web/components/TileCard.jsx:7, ./web/store.js:3
```

The candidate looked dead in a `src`-only scan; the full census (tests and the
web build) proves it live. The law is a proof, not a heuristic: a live import
refuses with its citation.

The held-out corpus has **no genuinely dead file**:

- `restic/internal/backend/cache/file.go` looked like one unused function; it
  is the `Cache` method set plus `isFile` used inside the file — live.
- `restic/.../file_windows.go` and `preallocate_linux.go` are build-tag files —
  live on their targets.
- The Rust text "orphans" (`cockpit`, `anarlog`) are `#[path]`-declared and
  appear in the compiler's dep-info — live.

The file-level >25% cut is **not earned**: a dead file must exist and be proved
dead, and a maintained held-out project does not carry one. The next law needs
a **compiler/LSP reference oracle** (the dep-info or rust-analyzer references)
and a real target with dead code; a text census is not a proof.

## Thirty-second stage: the compiler oracle proves a dead module

The compiler is the reference oracle. `--rust-cut-dead=FILE` runs
`cargo check --message-format=json`, collects every `dead_code` warning for the
file, and refuses unless **every** function in the file is warned dead. A whole
file whose every function is dead is a dead module; the cut removes the file
and its `mod` declaration, and the suite gates the result.

On `cockpit-core`, `src/modules/qoder_native_profile.rs`:

```
dead module: .../qoder_native_profile.rs (227 lines, 8437 bytes)
compiler: 6 dead_code item(s): text, millis, from_client, for_client,
  prepare_import, require_channel
mod: ./src/modules/mod.rs:78
cut: 100.0% of the file
suite before: cargo test --no-default-features --lib green
suite after:  cargo test --no-default-features --lib green
removed .../qoder_native_profile.rs
```

The file and the `mod` line are gone; `cockpit-core` is **77/77** green. This
is a **file-level 100% cut** with a per-cut compiler proof and a green-suite
gate.

The Go `deadcode` tool was also run. `glow` has **0** unreachable functions;
`restic` reports 14, but the files are live by build tag or platform:
`internal/debug/testing.go` is used by a Windows test, and `internal/selfupdate`
is behind the `selfupdate` build tag. The oracle must include the build tags,
not the default configuration only.

The held-out six-step now has a real file-level >25% cut in a third domain
(Rust): the dead module is 100% of its file, proved by the compiler. The TS/Go
file-level cuts still refuse (their candidates are live), and the project-level
>25% total is not claimed. The next laws are a tag-aware Go deadcode run and a
TS import-graph reachability oracle.

## Thirty-third stage: tag-aware Go, the TS dead body, and a wider grammar

**The Go oracle with build tags.** `deadcode -test -tags selfupdate` and
`GOOS=windows deadcode -test -tags selfupdate` on `restic`:

- Linux: the five `internal/data` helpers and the `internal/debug` test helpers
  are unreachable;
- Windows: a different set (`HandleAllUnknown…`, `TestSetSnapshotID`,
  `lookupUid/Gid`), and the debug helpers are reachable through the Windows
  test;
- with `-tags selfupdate`, the selfupdate package is reachable.

A function dead on one platform is live on the other, so no cross-platform
dead body exists; `glow` has 0 unreachable functions. The tag-aware oracle
refuses a cut that the default build would allow.

**The TS dead body.** The reference census over every source, script, test, and
web file finds `getMailLog` in `src/db.ts:384` with zero references:

```
dead body: ./src/db.ts:384 getMailLog (4 lines, 256 chars)
census: 0 references in 27 files; entry ./src/main.ts
suite before: npm run typecheck && npm run test:hide-ai green
suite after:  npm run typecheck && npm run test:hide-ai green
removed getMailLog from ./src/db.ts
report: 513 accepted (was 514)
```

The receipt cites the definition and the entry that never reaches it. The
`tsc` and `test:hide-ai` gates are green. This is a **dead body**, not a file;
`getMailLog` is 0.5% of `db.ts`.

**The prose grammar widens beyond entity/owner.** A new aggregation cue:

```
GET /api/pages/:pageId/tile-width-sum returns the sum of w for the tiles on the page
```

is parsed to `sum of <field> for the <entity> on the <owner>`; the route is
`SELECT SUM(w) AS total FROM tiles WHERE page_id = ?`, and the seeded witness
creates two tiles (`w: 2`, `w: 3`) and asserts `total == 5`:

```
✔ GET /api/pages/:pageId/tile-width-sum (prose)
selfdash npm test   377 passed (was 376)
```

The grammar is wider (a numeric field, an aggregate over a collection), but it
is still a cue set, not general prose-to-code.

The held-out ledger: TS 513 bodies / 26 ops; Go 2092 / 2; the Rust dead module
100% of a 227-line file; the TS dead body cut; the sum route. The TS/Go
file-level >25% cut and the Go operation basis remain open.

## Thirty-fourth stage: the Go lens widens, the dead file refuses

The Go AST lens now reads the two shapes the Python/TS lenses carry:

- a **build map**: `out := []T{}` (or `var out []T`, `make(...)`) +
  `for _, x := range xs { out = append(out, e) }` + `return out` is the
  engine's `Transform` with `map (x, e)`;
- a **guard**: `if pred { ... }` around the step is `Filter::Expr(pred, Some(x))`
  for both the build map and the accumulator.

Seven `rheo-go` tests cover the sum, count, build map, guarded build map, and
guarded reduce. The corpus operation counts remain small because real bodies
carry error handling and preambles outside the three-statement shape:

```
restic  2092 bodies, 2 operations (0.09%)
fzf      831, 1 (0.12%)
helm    1687, 3 (0.17%)
gosec   2314, 3 (0.12%)
yq       790, 2 (0.25%)
gojq     546, 0
```

The **tag-aware deadcode oracle** proves platform-dead bodies, not a
cross-platform dead file:

- `restic` Linux: five `internal/data` helpers and the `internal/debug` test
  helpers;
- Windows: a different set (`HandleAllUnknown…`, `TestSetSnapshotID`,
  `lookupUid/Gid`, `inode` in `integration_helpers_windows_test.go`);
- `-tags selfupdate`: selfupdate is live.

The Windows helper file is live (its `equals`/`nlink`/`createFileSetPerHardlink`
are used); only `inode` is dead, and only on Windows. A whole dead file is not
present in the held-out Go corpus, and the TS import graph has no production-dead
file (the integrations are dynamically loaded; `getMailLog` was a 4-line body).
The TS/Go **file-level >25%** cut remains refused; the Rust dead module is still
the only 100% file cut.

## What the run teaches rheo

1. **A binding is a promise/realization edge.** `BindPFlag(key, Lookup(flag))`
   is the same shape as a CLI verb and a route: a key the interior declares,
   a target that must resolve, and an effect that must observe it. The law is
   language-neutral; the pair extraction is the adapter. This is a new surface
   class the engine did not have.
2. **The hidden marker is syntax the adapter must read.** `man` is
   `Hidden: true`; reporting it as a hidden command would be a false finding.
   The law is "a hidden surface must be marked"; the spelling (`Hidden`, a
   `#[doc(hidden)]`, a route annotation) belongs to the adapter.
3. **A real project is canonical.** 4,920 lines produced one inert wire and no
   dead mass. The tool's telos on such a project is the **one defect LSP cannot
   see**, not a 25% rewrite. Compression is a property of overcomplex targets,
   and the ledger must refuse the gate when the corpus is canonical.
4. **The surface/interior ratio is the first question.** 15 interactions
   against 217 functions: the interior is not automatically justified by being
   referenced. The next law is semantic inertness — a binding that resolves but
   whose value no effect observes (the `debug` case one step later).

## Falsifiers

- A binding whose target resolves but is never read is reported coherent.
- A `Hidden: true` command is reported as a hidden surface.
- The repair changes behavior or fails the suite.
- A canonical project is claimed as a 25–50% condensation.
