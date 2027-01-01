# Summary

Baseline: rustc 1.100.1's own lexer and parser, see [bench/rustc_ref](../../../bench/rustc_ref/README.md).
Machine: 4-core Xeon VM at 2.1 GHz. Times are minimums over warm runs, and the orchestrator reran every
number below. `common.roze` is 4,245,972 bytes of code that is valid Rust and Rozette. `rust.rs` is 12 MB of
rustc's source.

| Phase | Implemented | Reviewed | Verified | 10x target |
|---|---|---|---|---|
| 1. Lexer | yes | yes | yes | memory yes, time no (5.9x to 7.3x for equal work) |
| 2. AST | yes | in progress | | |
| 3. Parser | | | | |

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
| `Tree` / `Builder`, once per file | 48 / 72 | |
| Read on demand, never stored | `Type` 28, `Pat` 28, `Stmt` 36, `Expr` 44, `Item` 76 | |

**Tests:** 38 with phase 1, all pass, 1.8 s wall time. Random trees compared with a plain copy, all 179 kinds, list lengths
up to 70,000, limits, rewinding, trees a million levels deep, exact spans.

rozec's numbers are for a **synthetic** tree with rustc's mix of nodes, until there is a parser:

| | rustc, `common.roze` | rozec, synthetic | |
|---|---|---|---|
| Nodes | 450,360 | 330,837 | |
| Heap | 48.34 MB | 3.63 MB | 13.3x |
| Walk in source order | 12.2 ms | 2.70 ms | **4.5x** |
| Walk per node | 27.1 ns | 8.2 ns | 3.3x |
| All nodes, children first | | 0.20 ms | |
| Build | | 4.59 ms | |

rustc's `ast::Crate` holds 75.28 MB. 26.61 MB of that is the tokens it keeps for `#[derive]`, which are left out above.
