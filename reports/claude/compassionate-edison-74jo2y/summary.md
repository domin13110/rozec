# Summary

Baseline: rustc 1.100.1's own lexer and parser, see [bench/rustc_ref](../../../bench/rustc_ref/README.md).
Machine: 4-core Xeon VM at 2.1 GHz. Times are minimums over warm runs, and the orchestrator reran every
number below. `common.roze` is 4,245,972 bytes of code that is valid Rust and Rozette. `rust.rs` is 12 MB of
rustc's source.

| Phase | Implemented | Reviewed | Verified | 10x target |
|---|---|---|---|---|
| 1. Lexer | yes | yes | yes | memory yes, time no (5.9x to 7.3x for equal work) |
| 2. AST | yes | yes | yes | memory yes, time no (1.9x to 3.4x for a pass that reads every node) |
| 3. Parser | in progress | | | |

What missed the target is in [handoff.md](handoff.md), the reviewers' self-assessments in
[self-assessment.md](self-assessment.md), and questions in [open questions.md](<open questions.md>).

## Phase 1: Lexer

`lexer.lex([u8]) -> Tokens` gives a one-byte `Kind` and the low 16 bits of the start per token, in separate
arrays. `pages` has the high bits, one entry for each further 64 KB. Ends are found by scanning again. Ordinary
comments are offsets in their own array, and errors are codes with a span. 64 bytes at a time are classified
with SIMD; anything with rules of its own goes through a path that lexes one token at a time. `names` turns
names into ids, for the parser to call.

| Type | Bytes | rustc |
|---|---|---|
| `lexer.Kind` | 1 | |
| A token | 3 | 12 in `rustc_lexer`, which has no start |
| A comment | 4 | |
| `lexer.Error` | 12 | |
| `lexer.Tokens` | 120, once per file | |
| `names.Name` | 4 | 4 (`Symbol`) |

**Tests:** 27, all pass, 0.4 s wall time (release). Every token kind and error code, block and page edges, all
21 examples, random input against an independent lexer including errors, and linear time. By the reviewer, not in the suite: 2,160
of 2,228 real Rust files give exactly rustc's tokens, and the rest differ where Rozette wants an error.

| | rustc | rozec | |
|---|---|---|---|
| `common.roze`, tokens, name ids and bracket matching | 39.3 ms | 5.48 ms | **7.2x** |
| `rust.rs`, the same | 159.6 ms | 27.0 ms | **5.9x** |
| `common.roze`, tokens only, against rustc's token trees | 39.3 ms | 3.25 ms | 12.1x, rustc does more |
| `common.roze`, against `rustc_lexer`, which stores nothing | 11.0 ms | 3.25 ms | **3.4x** |
| Heap of `common.roze`, with ids | 26.93 MB | 2.55 MB | **10.6x** |
| Heap of `rust.rs`, with ids | 92.24 MB | 7.72 MB | **11.9x** |

**Correction:** the first version of this report said 13.4x and 9.2x. The reference also timed rustc hashing
the source (MD5) and finding its lines, which rozec doesn't do. The reviewer found it, and the numbers
above are without it.

**Review:** tokens went from 5 to 3 bytes, two bugs were fixed (quadratic time after long names, two errors for
one broken label), the tests grew from 20 to 27, and 30 deliberate mistakes in the code were tried against them.

## Phase 2: AST

`ast.Tree` is two arrays: nodes of 8 bytes (kind, main token, one number) and `extra: Vec<u32>`. Nodes are in
postorder, so a last child needs no link, and node numbers have no gaps. `tree.get(Id<Expr>)` gives an `Expr`
to match on, and the same for patterns, types, statements and items. Spans are derived from tokens. One `Error`
node covers everything that can't be parsed. Nothing in `ast` is recursive.

| Type | Bytes | rustc |
|---|---|---|
| A node, stored | 8, and 11.0 with what it has in `extra` | 107.3 on average (`Expr` 64, `Item` 144, `Ty` 56, `Pat` 64) |
| `Id<T>` | 4 | 8 (`Box`) |
| `Tree` / `Builder`, once per file | 48 / 80 | |
| Read on demand, never stored | `Type` 28, `Pat` 28, `Stmt` 36, `Expr` 44, `Item` 76 | |

**Tests:** 41 with phase 1, all pass, 0.6 s wall time (release). Random trees compared with a plain copy, all 172 kinds, list
lengths up to 70,000, limits, rewinding, trees a million levels deep, exact spans, and 26 mistakes of a parser that
have to trap.

| Real trees, exported from rustc and rebuilt in rozec | rustc | rozec | |
|---|---|---|---|
| Heap, `common.roze` (450,360 and 325,945 nodes) | 48.34 MB | 3.63 MB | **13.3x** |
| Walk and read every node, `common.roze` | 12.27 ms | 3.62 ms | **3.4x** |
| Walk and read every node, 2 MB of rustc's source | 4.70 ms (reviewer's measurement) | 2.50 ms | **1.9x**, an estimate |
| Walk without reading, `common.roze` | 12.27 ms | 1.01 ms | 12.2x, rustc does more |
| All nodes, children first | | 0.19 ms | |
| Build, synthetic tree | | 4.65 ms | |

- rustc's visitor matches on every node to find its children, so "walk and read" is the like for like number.
- `common.roze` repeats itself, which helps branch prediction on both sides.
- rustc's `ast::Crate` holds 75.28 MB. 26.61 MB of that is the tokens it keeps for `#[derive]`, left out above.

**Review:** three forms from the rules that the tree couldn't hold (`super::super::x`, a type as a value in a `const`
block, `..` in a destructuring assignment), and items found by `walk` without their attributes, are fixed. Using an
outer list while an inner one is open now traps instead of putting the child in the wrong place.

**`package.blood` has `ffi: Ffi {}`** since the review. Only the trap tests need it, as each starts a process.
