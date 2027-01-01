# Summary

Baseline: rustc 1.100.1's own lexer and parser, see [bench/rustc_ref](../../../bench/rustc_ref/README.md).
Machine: 4-core Xeon VM at 2.1 GHz. Times are minimums over warm runs; the orchestrator reran every
number below. Comparisons use `common.roze` (4,245,972 bytes, valid Rust and Rozette).

| Phase | Implemented | Reviewed | Verified |
|---|---|---|---|
| 1. Lexer | yes | in progress | |
| 2. AST | | | |
| 3. Parser | | | |

## Phase 1: Lexer

### Implementation
`lexer.lex([u8]) -> Tokens` gives a one-byte `Kind` and a `u32` start per token, in separate arrays.
Ends are found by scanning again. Ordinary comments are offsets in their own array, and errors are
codes with a span. 64 bytes at a time are classified with SIMD; anything with rules of its own goes
through a one-token path, which can lex everything and is compared with the fast path in the tests.

| Type | Bytes | rustc |
|---|---|---|
| `Kind` | 1 | |
| A token | 5 | 12 in `rustc_lexer`, which has no start |
| A comment | 4 | |
| `Error` | 12 | |

Tests: 20, all pass, 1.3 s in total. Every token kind and error code, block edges, all 21 examples,
random input against an independent lexer.

| `common.roze` | Time | Rate | Heap held |
|---|---|---|---|
| rozec | 3.82 ms | 1,111 MB/s | 3.06 MB |
| rustc to token trees (`stream`) | 51.3 ms | 83 MB/s | 27.98 MB |
| rustc raw lexer (`lex`), stores nothing | 11.8 ms | 360 MB/s | 0 |

- 13.4x faster and 9.2x smaller than `stream`, but 3.1x faster than `lex`.
- `stream` also interns names and matches brackets, which rozec leaves to the parser. The
  implementer estimates 8.5x and 7x with both added. rozec also validates UTF-8, checks escapes and
  keeps comments.
