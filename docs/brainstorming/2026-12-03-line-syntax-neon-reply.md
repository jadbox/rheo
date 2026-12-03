### 1. `LineSyntax` vs. adapter-supplied token stream

**Verdict: `LineSyntax` is a loser as a multi-language seam.** It is a flag table for a hardcoded Rust/JS string scanner, not a syntax boundary.

The codebase already shows the cost in [optimize.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs):
- `locals: &[&str]` already sits outside [`LineSyntax`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L557-L569), `bare_binding: bool` is a Python-specific flag, and `comment: &str` cannot express block comments (`/* ... */`) or multiple comment forms.
- Every helper inside the line laws re-lexes raw bytes and disagrees with `syntax.mask`:
  - [`inline_returns_with_syntax`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L618-L619) checks raw `line.contains(syntax.comment)` (refusing `url = "https://..."` and `color = "#fff"`).
  - [`fold_return_locals_with_syntax`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L791-L795) calls [`mention_count_with`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L462-L502), which uses its own `"`/`'` scanner—ignoring `syntax.mask`, skipping Python f-strings (`return f"{a} {b}"` counts `0`), and overcounting TS template text.
  - [`uses_elsewhere`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L1899-L1911), [`call_reads_once`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L927-L942), [`mutates`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L947-L976), [`effect_free_in_call`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L1264-L1306), and [`top_level_operator`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L1327-L1356) all run separate unmasked scans with hardcoded Rust/TS keywords and operators (`is_word` even drops `$`, violating law 15).

**Smallest general seam (aligned with [0163-one-adaptation-fold.md](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/docs/decisions/0163-one-adaptation-fold.md#L20)):**
One **adapter-lexed token stream** (`Token { kind: TokenKind, start: usize, end: usize }`) with a small closed `TokenKind` (`Ident`, `DeclKw`, `ReturnKw`, `DeclAssign`, `Assign`, `Op`, `Literal`, `Comment`, `Delim`, `Terminator`, interpolation tokens) **plus** a minimal non-lexical descriptor (`tail_is_return: bool`, plus the Q3 locality/purity hooks). A token stream alone does not decide whether a bare tail is a return, so keep that one statement-level fact as data—never as string-scanning flags.

**Fourth-language generality (Go):**
Go has `x := expr` (local declaration), `x = expr` (reassignment to an existing/outer/named-return variable), `` `raw ${x}` `` (non-interpolated raw string), and both `//` and `/* ... */`. Extending `LineSyntax` forces new fields and `if syntax.flag` branches into every law. With adapter token kinds, Go lexes `:=` as `DeclAssign` and `=` as `Assign`, and the laws do not change.

**Smallest distinguishing tests (falsifiers):**
1. **Fourth language (Go):**
   ```go
   x := a + 1
   return x
   ```
   vs.
   ```go
   x = a + 1
   return x
   ```
   The first must inline to `return a + 1`; the second must refuse. `LineSyntax` (`bare_binding: bool` + `locals: &[&str]`) cannot express both (`true` accepts `=` and misses `:=`; `false` rejects `:=`). A token stream separates `DeclAssign` from `Assign` with zero law branches.
2. **Already failing today on Python (language #3):**
   ```python
   y = a or f()
   return y.strip()
   ```
   [`top_level_operator`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L1327-L1356) only checks punctuation, so [`primary("a or f()")`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L1360-L1391) returns `true` (ends in `)`) and `inline_returns_with_syntax` emits `return a or f().strip()`—**silent precedence corruption**. An adapter lexer tags `or` (and `and`/`not`/`in`/`is`/`if`/`else`) as `TokenKind::Op`, so the shared law parenthesizes `(a or f()).strip()`.

---

### 2. `mask: fn(&str) -> Vec<bool>` vs. interpolation token kind

**Verdict: `mask: fn(&str) -> Vec<bool>` is a loser for interpolation.**

A 1-bit byte mask erases the distinction between four different things: normal code (`{ name }` object literal), interpolation delimiters (`${`/`}` vs `{`/`}`), interpolated expressions, and non-expression interpolation metadata (Python format specifiers `:spec`, conversions `!r`/`!s`/`!a`, and debug `=`).

The leak is already visible in the code:
- [`object_inside`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L1151-L1158) already has to reverse-engineer interpolation by peeking at both TS (`bytes[index - 1] == b'$'`) and Python (`!code[index]`) conventions inside the shared law.
- [`code_mask_py`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/code_source.rs#L1523-L1592) blindly counts `{`/`}` without tracking inner quotes (`f"{d['}']}"` breaks), rejects `rf"{x}"` in [`is_fstring_prefix`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/code_source.rs#L1580-L1592) because `r` is alphanumeric, ignores triple-quoted strings, and marks the entire `{...}` body as code.

**Smallest general representation:**
Paired delimiter tokens (`InterpOpen` / `InterpClose`) surrounding ordinary code tokens, with format/conversion tails lexed as `InterpSpec` (not `Ident`) and self-documenting expressions flagged as `InterpDebug` (so any law refuses to rewrite inside them). Plain strings and Rust `format!("{name}")` simply emit `Literal`—zero special cases in the laws.

**Real failures that force the change (both pass `py_compile` and silently corrupt runtime output today):**
1. **Format-specifier collision:**
   ```python
   def fmt(n):
       x = 2
       return f"{n:x}"
   ```
   `code_mask_py` marks `x` after `:` as `true` (code). `inline_returns_with_syntax` rewrites this to `return f"{n:2}"`—valid Python that passes `py_compile` and silently changes `fmt(255)` from `"ff"` (hex) to `"255"` (width-2 decimal). Likewise `s = f(); return f"{val!s}"` becomes `return f"{val!f()}"` (`SyntaxError`).
2. **Debug f-string (`f"{x=}"`):**
   ```python
   def show(user):
       x = user.name
       return f"{x=}"
   ```
   Rewrites to `return f"{user.name=}"`—passes `py_compile` and silently changes `"x='Ada'"` to `"user.name='Ada'"` because the source spelling of the expression is observable output.

**Concrete falsifier:** `fmt` and `show` above must both **refuse** (`n == 0`). Under `Vec<bool>`, both rewrite; under paired interpolation tokens (`InterpOpen` / `InterpSpec` / `InterpDebug` / `InterpClose`), `:x` is never an `Ident` and `InterpDebug` refuses substitution.

---

### 3. Is `fold_return_locals` one law across Rust, TS, and Python, or is the proof language-specific?

**Verdict: One rewrite law, but the proof obligations are inherently language-specific once the RHS leaves closed atomic literals.**

Split the mechanism from the proof:
- **The rewrite law is one shared rule** (linear β-reduction of a contiguous binding run into `return`): fold `x = v` into `return E` when (1) `x = v` introduces a fresh local, (2) `x` is used once in `E` and nowhere else, (3) `v` is pure and movable to `x`'s evaluation point in `E`, and (4) no kept statement between `x = v` and `return E` writes or shadows any free variable of `v` (nor does an earlier subexpression in `E` reorder/short-circuit an effect).
- **The proofs of (1) and (3) are inherently language-specific:**
  - **Locality (1):** Rust `let` and TS `let`/`const` guarantee a fresh local; TS `var` hoists across blocks; Python bare `name = value` is an **observable write to outer state** if `global name` or `nonlocal name` appears anywhere in the function.
  - **Purity/commutation (3):** [`literal_value`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L504-L542) currently admits *any* expression without `(` or `?`, which is unsound for different reasons in every language:
    - **Python:** `obj.attr` (`@property`/descriptors), `a + b` (`__add__`), and `xs[i]` (`__getitem__`) execute arbitrary user code.
    - **TypeScript:** `obj.prop` (getters/`Proxy`) and `a + b` (`valueOf`/`toString`) execute arbitrary user code.
    - **Rust:** `a.field` is a pure projection, but `xs[i]` and `a / b` panic (order-sensitive), `&mut x` / moves / `Drop` / temporary lifetimes are position-sensitive, and `let x = ...` shadowing captures moved names.
- **Additional live bug in both laws today:**
  - [`fold_return_locals_with_syntax`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L785-L816) folds an earlier binding *past* a later kept binding without checking whether the kept line writes or shadows a free variable of the folded RHS.
  - Note also that generalizing [`inline_returns_with_syntax`](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/optimize.rs#L629-L636) from bare `return x` to arbitrary `return E(x)` introduced the same gap: `let b = g(); return f() + b;` or `let b = g(); return a && b;` reorders or short-circuits `g()` because it only checks `masked_word_count == 1`.

**Smallest general rule:**
Keep **one** `fold_return_locals` law over the token stream, and either:
- restrict the shared default purity predicate to **closed atomic literals** (numbers, non-interpolated strings, booleans, `None`/`null`/`undefined`—zero free variables, zero operators/member access) while requiring the adapter's `is_fresh_local(body_tokens, name)` check, **or**
- parameterize the single law by two adapter proof predicates `(is_fresh_local, is_pure_value)` plus one shared **non-interference check** (never fold a binding whose free variables are written or shadowed by a later kept statement).

**Concrete falsifiers:**
1. **Language-specific locality (Python `global`—fails even on a literal RHS `1`):**
   ```python
   def reset():
       global status
       status = 1
       return status
   ```
   `fold_return_locals_with_syntax` folds `status = 1` into `return 1`, silently deleting the global mutation. Neither Rust (`let status = 1;`) nor TS (`const status = 1;`) has this failure mode.
2. **Intervening reassignment/shadowing (live silent corruption in Python and Rust today):**
   ```python
   def f(x):
       a = x
       x = x + 1
       return a + x
   ```
   (and Rust: `let a = x; let x = x + 1; return a + x;`). `a = x` passes `literal_value`, `x = x + 1` is kept (self-reference), and `a` folds past it into `x = x + 1; return x + x`—changing `f(10)` from `21` to `22`.
3. **Language-specific purity (Python `@property` / TS getter vs. Rust field):**
   ```python
   def f(obj):
       a = obj.count   # @property or JS getter with side effect / mutable backing
       b = obj.step()  # kept (contains `(`)
       return a + b
   ```
   `obj.count` has no `(` or `?`, so `literal_value` moves it past `obj.step()`, changing the observed result.
neon-exit=0
