# Summary

Baseline: rustc 1.100.1's own lexer and parser, see [bench/rustc_ref](../../../bench/rustc_ref/README.md).
Machine: 4-core Xeon VM at 2.1 GHz. Times are minimums over warm runs, and the orchestrator reran every
number below. `common.roze` is 4,245,972 bytes of code that is valid Rust and Rozette. `rust.rs` is 12 MB of
rustc's source.

| Phase | Implemented | Reviewed | Verified | 10x target |
|---|---|---|---|---|
| 1. Lexer | yes | yes | yes | memory yes, time no (5.9x to 7.3x for equal work) |
| 2. AST | yes | yes | yes | memory yes, time no (1.9x to 3.4x for a pass that reads every node) |
| 3. Parser | yes | yes | yes | tree memory yes (12.5x to 13.5x), time yes on `common.roze` (10.6x), **no on `varied.roze` (8.2x)** |

What missed the target is in [handoff.md](handoff.md), the reviewers' self-assessments in
[self-assessment.md](self-assessment.md), questions in [open questions.md](<open questions.md>), and a later review of readability and struct packing in
[code review.md](<code review.md>).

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

## Phase 3: Parser

`parser.parse(src, tokens, mut names) -> Parsed` is recursive descent with at most three tokens of lookahead and
no backtracking. It always gives a whole tree and a list of errors, which are codes with two token numbers. It only
fails for files of more than 2^24 tokens. Nesting is limited to 500 levels.

| Type | Bytes |
|---|---|
| `parser.Error` | 12 (69 codes of 1 byte) |
| `parser.Parsed` | 72, once per file |
| `Parser` | 296, once per file |
| `names.Names` | 72, once per compilation |
| A name of up to 15 bytes | 16, and 16 to 32 for its slots in the table |

**Tests:** 85 in the whole suite, all pass, 3 to 6 s wall time (release).

Source to tree, so with lexing and name ids. Best of 7 interleaved rounds on the final code, run by the orchestrator:

| | rustc | rozec | |
|---|---|---|---|
| `common.roze`, time | 105.4 ms | 9.97 ms | **10.6x** |
| median | 108.0 ms | 10.52 ms | 10.3x |
| `varied.roze`, time | 193.4 ms | 23.6 ms | **8.2x** |
| median | 205.1 ms | 24.9 ms | 8.3x |
| `common.roze`, tree | 48.34 MB | 3.58 MB | **13.5x** |
| `varied.roze`, tree | 71.76 MB | 5.73 MB | **12.5x** |
| `common.roze`, everything held | 75.28 MB | 5.58 MB | 13.5x |
| `varied.roze`, everything held | 79.22 MB | 9.99 MB | 7.9x |
| `common.roze`, read every node | 12.7 ms | 4.02 ms | 3.2x |
| `varied.roze`, read every node | 17.2 ms | 8.72 ms | 2.0x |

The VM was noisy: some rounds took twice as long, on either side, and test processes left behind by the reviewer's deliberate mistakes ran
during the first rounds. So the ratios are good to about 5%. The reviewer's own table in [handoff.md](handoff.md) has 10.4x and 8.5x. It also
measured 6.7x for a file of 200 KB, which the orchestrator didn't repeat.

`varied.roze` is 6.4 MB of rustc's own source, changed to what both languages have. `common.roze` repeats the
examples, so it flatters branch prediction and the name table. **`varied.roze` is closer to real code.**

**Review:** `map[0]` and a game's own `struct Box` were errors, though they are valid; both are accepted now. Seven more
mistakes were fixed, the table of names was rewritten, and 1,044 random sources are now compared with rustc's trees in the suite.

**Checked by the orchestrator:** the trees of both corpora are byte for byte the same as rustc's, and `rustc_shapes.txt` comes out the same when
made again. Of 12 deliberate mistakes, 10 were caught. One of the other two was serious (two long names with the same hash could
have become one name without a test noticing) and has a test now. The other only changes where parsing goes on after a broken item in an `impl`. `#![a]` with nothing below it gave two
errors and now gives one.

**Changes to earlier phases:** the builder trapped on `struct A<T>(T) where T: B;` and now takes the `where` after the
fields of a tuple struct. `names` starts with 42 known words. The synthetic `bench/ast.blood` is gone.

## After the review of readability

The recommended fixes of [code review.md](<code review.md>) are applied, without a measurable change in time or memory:

- **Lexer and names:** `lex_blocks` is in parts, 2-byte starts are hidden in `Starts`, the layout of a name is in one place, and the bits of the character classes have names and a test.
- **Syntax tree:** all bits are in `layout.blood`, `many` has real names, and `a.plus(b).plus(c)` replaces nested calls.
- **Parser:** `skip` is in six parts, the rules for expressions are a struct (`Rules`), and misleading names are gone.
- **Check:** old and new gave the same trees, errors and places for 645,000 broken sources.
- **Bug found by more random seeds:** the change that made `#![a]` a single error left the rest of the attribute without any error where a value was expected, as
  in `let a = #![b] c;`. `InnerAttribute` covers all of it now.

[CLAUDE.md](../../../CLAUDE.md) explains the code for whoever goes on.

## Final state

- **Gate:** `blood check` is ok. `blood test` passes 86 of 86 in dev and release, and 1,000 more seeds of random tokens pass. `blood lint` exits with 1
  because of 10 `unwired_export` warnings: functions for reading the tree that no later phase calls yet.
- **10x target:** reached for memory in all phases, except for everything held on `varied.roze` (7.9x). In time it is only reached by lexer and parser together
  on `common.roze`, not on `varied.roze`, not by the lexer alone and not for reading the tree.
- **Questions:** 32 in [open questions.md](<open questions.md>). The ones that change most code are 15 to 19, 21 and 22.

**Left for later phases**
1. Name resolution: everything about `use`, missing `pub`, folders, Scripts, and `Box` and the like in a file with `use a::*`.
2. Type checker: `list[0]`, `Option<Option<T>>`, `1 = 2` and the other rows of COMPILER.md section 13 that need types.
3. What a kind of file allows: functions without a body, `-> const {}` and `Index` outside of declarations.
4. Speed: see "Left to try" in handoff.md. Parsing files in parallel is the most promising.
5. `ffi: Ffi {}` in `package.blood` is only needed by the test "mistakes of a parser trap".
