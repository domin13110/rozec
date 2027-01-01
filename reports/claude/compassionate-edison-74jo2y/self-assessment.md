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
