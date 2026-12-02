# 2026-12-02 — The counter as a State effect (E6)

## Question

Can the two stateful counter templates become one catalog kind without a
`CounterSpec`, and does a state part compose with a value part on one page?

## What exists

- `COUNTER_TEMPLATE` (submit counter): a `static VIEWS: AtomicUsize`, a page
  that replaces `[[label]]` with `VIEWS.load()`, a POST that
  `fetch_add(1)` then 303s, and a form added when the page has none.
- `RENDER_COUNTER_TEMPLATE` (view counter): the same static, a page that prints
  `Page rendered {views * MULTIPLIER} times.`, a GET that `fetch_add(1)`, and
  no form.
- Two `Goal` and two `Rust` variants, two renderers, two sets of generated
  tests. The page is a string, not a page IR, so a roll cannot compose with it.

## Decision

**One `counter` effect, class `State`, in the same `PageCatalog`.** A State
kind has its own row table because its contribution is not a page-body
template: it is a set of server-side additions plus a page fragment.

```text
StateRow { target, imports: [use …], statics (holes), on_submit, on_render,
           fragment (a Rust expression reading `views`), helpers }
```

- **The page decides the increment, not a hidden kind.** A state part whose page
  carries a form increments on POST (the visitor submits); a page with no form
  counts its own renders (a GET increments). Both rows are in the catalog; the
  writer chooses by the page's own markup, which is data.
- **The state is an axis.** `Env::STATE` is already in `ENV_AXES`; the page
  signature gains `state: usize` in axis order, and `serve` computes `views`
  before the call. A page with a roll and a counter takes `(seed, state)`.
- **The fragment is one expression.** Every state row's page contribution is
  `out.push_str(&views.to_string())`; the row's statics and handler carry the
  multiplier.
- **Composition is real.** The counter page's text is ordinary text parts around
  the state part, so `hello [Roll 2d6] and visitor [[visits]]` is one page: the
  roll renders into the same `out`, the state part appends the count.
- **Equivalence, not bytes.** The two prompts keep their behaviour (submit vs
  render counting, the multiplier) and their generated tests; the surrounding
  template is the shared effect server, so the counter no longer owns a server.

## Load laws

- A Value kind has page rows and no state rows; a State kind has state rows and
  no page rows. Either table's holes are checked against the schema at load.
- A page with two state parts refuses by name until a state part names its own
  static: one counter, one static.

## Losers

`COUNTER_TEMPLATE` and `RENDER_COUNTER_TEMPLATE` as whole servers, and the
`RustCounterServer` / `RustRenderCounterServer` goal and artifact variants.
Recorded so they are not revived as "simpler": each owned its own server and
could not compose with another effect.
