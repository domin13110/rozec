# Benchmarks

The corpus is generated from `research/langauge_examples` and rustc's source, and not in git. [rustc_ref/README.md](rustc_ref/README.md)
says how to build the rustc reference and write `common.roze`, `varied.roze`, `real.roze` and `rust.rs` in `bench/corpus/`.

## Lexer

```sh
blood run --release bench.lexer.main              # common.roze and real.roze
blood run --release bench.lexer.main -- FILE...   # other files
```

Each file is read once and lexed 200 times in two modes, named after those of `rustc_ref`:

- `lex`: one `lexer.lex` call. It checks the UTF-8, makes and frees all arrays.
- `stream`: the same, then gives each name an id with `names.Names` and matches the brackets, which are the
  other two things that rustc's `stream` does. The bracket matching exists only here: the parser won't need it.

Every line gives:

- `heap`: the bytes that the tokens hold, as the capacity of their arrays, and in `stream` also 4 bytes for each
  name. The table of different names isn't in it: 32 to 64 bytes each, and the text of those over 15 bytes.
- `tokens` (with `Eof`), `comments` (not doc comments), `errors`, `names`, `different` names and `unmatched` brackets.
- `allocated`, `allocs`: all heap that one call asks for, counted by the runtime, including what it frees.

Compare with `rustc_ref`. Its `stream` does the same work as `stream` here, except:

| | rustc | rozec |
|---|---|---|
| Only one does it | Keeps an end for every token, trees of the brackets, ids for literals | Keeps comments, checks UTF-8 |
| `lex` | Stores nothing, knows no keywords and no compound operators, checks no escapes | Does all of that |

`rust.rs` isn't Rozette, so the lexer reports errors in it: `b'a'`, `#` in macros.
`common.roze` and `real.roze` repeat the same 21 files, which branch predictors like, in both lexers.
Blood checks array bounds like Rust. It also checks overflow, which rustc ships without, except in
the block loop (`@overflow(wrap)`), whose bit tricks wrap on purpose.
Run nothing else meanwhile: on a shared machine the same binary can take 1.5 times as long.

## Parser

```sh
blood run --release bench.parser.main              # common.roze, varied.roze and real.roze
blood run --release bench.parser.main -- FILE...   # other files
```

Each file is read once, and then 200 times:

- `parse`: source to syntax tree, like `rustc_ref parse`. Lexes, makes a new table of names, and parses. `lexing` and `parsing` are
  the two parts of it. Giving names their ids is a part of `parsing`.
- `walk`: visits every node of the tree in source order (`Tree.walk`).
- `read`: the same, and turns each node into its enum with `Tree.get`, as a pass over the tree does.

`heap` is what is held at the end, as the capacity of all arrays: `tree`, `tokens`, which give nodes their places, and `names`. `allocated` and
`allocs` are all heap that one `parse` asks for, counted by the runtime, including what it frees.

Compare with `rustc_ref parse` and `rustc_ref walk` on the same file:

- `common.roze` repeats the same 21 files, which branch predictors like, on both sides. `varied.roze` is real code that doesn't repeat
  itself. Both parsers give the same tree for both files, checked by writing them out as text. The tests do the same for many small
  sources, see `rustc_ref shapes`.
- rustc's `heap` is its tree with the tokens that it keeps for `#[derive]`, and `tree` is without those. It doesn't count the source and its lines.
- rustc's visitor matches on every node to find its children. `walk` uses a table for that, so `read` is the fairer number.
- One node isn't the same on both sides: a name as an expression is an `Expr` with a `PathSegment` in rustc, and a statement has a node of its own. So
  compare the totals, not only the numbers for each node.
- Blood checks overflow and array bounds. rustc ships without the first, and with PGO. `blood build --pgo` needs the profile library of Clang
  (`libclang-rt-18-dev` on Ubuntu), and made `parse` 3 to 5% faster on code that it wasn't trained on. None of the numbers use it.
