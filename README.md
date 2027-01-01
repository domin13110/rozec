# rozec
Rozette Compiler written in Blood. Rozette -> Luau for Roblox and standalone Luau.

## Layout

Each phase is one namespace in its own folder and doesn't import the others' internals.

| Folder | What |
|---|---|
| `lexer/` | Source bytes to tokens: `lexer.lex(src)`. `kind.blood` has the token kinds, `error.blood` the errors, `scan.blood` finds the end of one token, `lex.blood` is the lexer itself |
| `names/` | Names to `u32` ids: `names.Names.add(src, start)`. For the parser to call on each `Ident` |
| `bench/` | Benchmarks and the rustc numbers to compare with, see [bench/README.md](bench/README.md) |
| `research/` | The language: [RULES.md](research/RULES.md), [COMPILER.md](research/COMPILER.md) and the examples |

## Commands

Needs [Blood](https://github.com/anomalyco/blood) 0.0.30 and Clang 16 or newer. Run them in this folder.

```sh
blood check                              # types and ownership
blood lint
blood test                               # all tests, add --release for optimized code
blood test --seeds 1000:300 -k random    # more random input for the lexer
blood run --release bench.lexer.main     # lexer benchmark, needs the corpus from bench/README.md
```
