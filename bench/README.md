# Benchmarks

The corpus is generated from `research/langauge_examples` and rustc's source, and not in git. [rustc_ref/README.md](rustc_ref/README.md)
says how to build the rustc reference and write `common.roze`, `real.roze` and `rust.rs` in `bench/corpus/`.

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
  name. The table of different names isn't in it: 16 to 32 bytes each, 4 more and the text.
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

## Syntax tree

```sh
blood run --release bench.ast.main
```

**The tree is synthetic**, as there is no parser to make a real one. `ast.blood` has a small grammar whose choices are
as frequent as the nodes that `rustc_ref count` finds in `common.roze`, and makes as many nodes as `common.roze`
should have, 331,000. The choices are random, which is harder for the branch predictor than real code, and much harder
than `common.roze`: that repeats the same 4,000 nodes 81 times, which also makes rustc's walk over it fast.
It runs 200 times:

- `build`: makes the tree with `ast.Builder`, as a parser would. Most of this time is the grammar itself.
- `walk`: visits every node in source order, each before its children (`Tree.walk`).
- `all`: visits every node, children first (`Tree.all`).
- `read`: `walk`, and turns each node into its enum with `Tree.get`, as a pass over the tree does.

`heap` is the capacity of the arrays, mostly decided by `Builder.new` from the number of tokens. Compare `heap`, `walk` and
`read` with `rustc_ref walk`, which visits the real `ast::Crate` of `common.roze`. rustc's visitor matches on every node
to find its children. `walk` uses a table for that, so for a pass that looks at the nodes `read` is the fairer number. One node isn't the same on both sides: rustc has 450,360 for that file, because a
name as an expression is an `Expr` with a `PathSegment`, and a statement has a node of its own. So compare the
totals, not only the numbers for each node.
