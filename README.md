# rozec
Rozette Compiler written in Blood. Rozette -> Luau for Roblox and standalone Luau.

[CLAUDE.md](CLAUDE.md) explains the code in more detail, and what is next.

## Layout

Each phase is one namespace in its own folder and doesn't import the others' internals.

| Folder | What |
|---|---|
| `lexer/` | Source bytes to tokens: `lexer.lex(src)`. `kind.blood` has the token kinds, `error.blood` the errors, `scan.blood` finds the end of one token, `starts.blood` stores where tokens start, `lex.blood` is the lexer itself |
| `names/` | Names to `u32` ids: `names.Names.add(src, start)`. `words.blood` has the names that the rules know, such as `i32` and `derive`, which have the same id in every table |
| `ast/` | The syntax tree of one file. The parser makes it with an `ast.Builder`, later phases read it with `tree.get(id)`, which gives enums such as `ast.Expr`. Start at the top of `tree.blood` and `build.blood`. `path`, `type`, `pat`, `expr` and `item.blood` have the syntax, `kind.blood` and `layout.blood` how it is stored, `span.blood` where it is in the source. Uses only `names.Name` |
| `parser/` | Tokens to the syntax tree: `parser.parse(src, tokens, mut names)` gives an `ast.Tree` of the whole file, also when it has errors. Start at the top of `parse.blood`. `stmt`, `expr`, `pat`, `type` and `item.blood` have the syntax, `error.blood` every mistake that it finds. `rustc_shapes.txt` has sources with the tree that rustc makes of them, for a test |
| `bench/` | Benchmarks and the rustc numbers to compare with, see [bench/README.md](bench/README.md) |
| `research/` | The language: [RULES.md](research/RULES.md), [COMPILER.md](research/COMPILER.md) and the examples |

## Commands

Needs [Blood](https://github.com/anomalyco/blood) 0.0.30 and Clang 16 or newer. Run them in this folder.

```sh
blood check                              # types and ownership
blood lint
blood test                               # all tests, add --release for optimized code
blood test --seeds 1000:300 -k random    # more random input
blood run --release bench.lexer.main     # lexer benchmark, needs the corpus from bench/README.md
blood run --release bench.parser.main    # source to syntax tree, needs the same corpus
```
