# Self-assessment of the reviews

The question: "Knowing that this implementation is being compared against code written by a genuinely
exceptional 10× engineer, would I put my professional reputation on the line for the quality of my work?"

## Phase 1: Lexer

### Round 1: no
- Memory was 9.2x, and the reference counted work that rozec doesn't do. Corrected, it was 8.8x.
- The tests passed with a serious bug of my own in them: a template that opened right at a 64 KB boundary lost its
  place. Only the benchmark's error count showed it. No test had a source over 64 KB with anything but `a;`.
- Errors were only checked by examples. Both real paths share the code that finds them.
- The comparison with equal work was an estimate.

*Done:* 3-byte tokens, a corrected reference, tests around every page boundary and over many pages, a second
implementation of every error in the reference lexer, `names/`, a real `stream` benchmark, and a corpus that
doesn't repeat itself.

### Round 2: uncertain
- I had removed the stored comments to save 4 bytes each. Finding them again took 6 times as long as lexing.
- 30 deliberate mistakes in the code: 3 survived. Two mattered (the last surrogate `\u{DFFF}`, and a raw name 16
  or 17 bytes before the end of the source). The third needs a name and its own start to share a 32-bit hash.

*Done:* comments are stored again, and both gaps have a test that now fails on the mistake.

### Round 3: yes for correctness and memory, no for the time target
**I would put my name on:**
- Correctness. Random input (700 seeds of 5,000 sources) gives the same tokens, ends, comments and errors as an
  independent lexer. 2,160 of 2,228 Rust files give exactly rustc's 4,708,853 tokens, with the same rough class. Of
  the others, 67 have an error that Rozette wants (`b'a'`, `#` in macros) before the first difference, and 1 is a
  `#!` line that the comparison tool, not rustc, calls a token.
- No slow inputs: 20 hostile sources of 4 MB take 1.6 to 107 ms each.
- Memory: 10.6x and 11.9x with ids, measured.

**I would not claim:**
- "10x faster than rustc." With equal work it is 5.7x to 7.3x, see [handoff.md](handoff.md).
- That an exceptional engineer couldn't find more in the block loop. Three attempts to speed it up failed.
- That names are used as the parser will want them: `names/` is tested and measured, but nothing calls it yet.
- Rust's rules were compared by token and rough class. Error positions have only my own second reading of the
  rules behind them, not rustc's.

## Phase 2: AST

### Round 1: no
- The tree couldn't hold everything in the rules. `super::super::shop` had no form of its own, `return dyn Instance;` in a
  `const` block (COMPILER.md, section 12) trapped when read, and `Agent { name, .. } = agent` lost its `..`.
- Adding to an outer list put the child in the inner one without a word.
- After a syntax error, the parser had no way to put half a call into an `error` node: lists of expressions didn't fit, and
  what wasn't in a list stayed behind as a node without a parent.
- `walk` and `all` gave items without their attributes, and a `pub let` twice, once as private.
- The only speed reported for reading was in an order that few passes want.

*Done:* all of these are fixed and tested. Measured with real trees.

### Round 2: uncertain
- My own first version mixed up a flag of `mut self` with half a token. The random test found it.
- With 1,500 more seeds the random test failed once, because it made a type without brackets the receiver of a method. That was a mistake in the
  test, not in the tree.
- 180 random mistakes in the code, and each of the 27 `assert`s removed once. Closing the wrong list, a stale mark and reading past the end of a list
  could still go unnoticed by the tests.

*Done:* 26 mistakes of a parser are now tested to trap, each in a process of its own.

### Round 3: yes for correctness and memory, no for the time target
**I would put my name on:**
- Every form in the 21 examples, RULES.md and COMPILER.md has a place. Checked by reading them one by one, not by a parser.
- 1,800 seeds of 20 random trees are read back exactly, with spans. Every kind is covered.
- What is left of the removed `assert`s can't be reached through the public functions, or needs 2^32 nodes.
- Memory: 13.3x, on the real tree of `common.roze`.

**I would not claim:**
- "10x faster than rustc." That holds for one walk over one repeating file. A real pass is 1.9x to 3.4x, see [handoff.md](handoff.md).
- That every mistake of a parser traps. A node that gets no parent, an id used after `rewind`, and two children in the wrong order where neither is the last
  are not noticed. Comparing the length of `walk` with `Tree.len` finds the first.
- That the functions are pleasant to use: five small sources were built with them by hand, but no parser has been.

## Phase 3: Parser

### Round 1: no
- Two errors on valid code. `map[0]` was an error for every map, and a game couldn't have its own `struct Box` or `use shop::Box`.
- `impl A { let x = 1; .. }` gave two errors, `` `{a;}` `` too, and `;` between fields gave one wrong `Unclosed` and two more after it. In two thirds
  of the places where a `,` became a `;` in the examples there were two errors or more (now 30%).
- `&raw const a` and `use std::{thread}` weren't found, and a statement such as `match a {}.b()..{c} - d;` was read differently than in rustc.
- The claim that matters most, the same trees as rustc, was only backed by a tool outside the repository.
- 7.7x in time on real code.

*Done:* all of these fixed and tested. `parser/rustc_shapes.txt` has 1,044 random sources with what rustc makes of them, of which 638 are errors, and
`rustc_ref shapes` writes it. Names take less time.

### Round 2: uncertain
- My first hash for names put all that differ in the 8th byte into the same slots. No test saw it, so there is one now, and it found a second weakness with long names.
- 320 deliberate mistakes in the parser with the new test: 52 went unnoticed (16%, against 25% before). Most of those change nothing that can be seen, such as the order of
  errors that are in order already. About 15 showed a missing test, such as the last valid tuple index, the exact limit of nesting, `#[a]` in front of a type parameter, or a body
  on the next line without its `{`. The last one lost the statement there, which is fixed.
- I only saw the beginnings of the examples checked at 1 place in 61.

*Done:* tests for those. Of 100 more mistakes after that, 12 went unnoticed. Two showed code that did nothing, which is gone, and the others that matter have a test now. Every beginning that ends with a whole token was checked once (none failed). The test does every fifth, as all take 3 seconds.

### Round 3: yes for correctness and the memory of the tree, no for the time target
**I would put my name on:**
- The trees. `common.roze` and `varied.roze` give byte for byte what rustc's tree does. Of over 300,000 more random sources, no valid one gave another tree, except for
  the pattern `(| ..)`, which is no valid Rust. rustc rejects `for <T>::a in b` and `where <T>::a: b`, and rozec doesn't (question 32).
- What it does with mistakes. With one token left out, 98% of the 6,514 sources give at most one error. The nonsense in the tests, and 17,500 random mixes of it, take linear time at 400 KB each.
- The limits. The deepest sources need less than 384 KB of stack, and 768 KB in a dev build.

**I would not claim:**
- "10x faster than rustc." It is 8.5x on real code, and 6.7x for a file of 200 KB, see [handoff.md](handoff.md).
- That every rule is checked. What needs types, names or other files is left to later phases, now with `list[0]`, and with `Box` in a file that has a `use a::*`.
- That the places of errors are the best ones. They were checked against what I expect, as rustc reports them as text.
- That templates, `const` blocks as types and declarations are as well tested as the rest. rustc doesn't have them, so they only have tests written by hand.
