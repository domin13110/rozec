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
