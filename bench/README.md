# Benchmarks

The corpus is generated from `research/langauge_examples` and not in git. [rustc_ref/README.md](rustc_ref/README.md)
says how to build the rustc reference and write `bench/corpus/common.roze` and `real.roze`.

## Lexer

```sh
blood run --release bench.lexer.main              # both corpora
blood run --release bench.lexer.main -- FILE...   # other files
```

Each file is read once and lexed 200 times, and every line gives:

- `min_ns`, `median_ns`: one `lexer.lex` call. It checks the UTF-8, makes and frees all arrays.
- `heap`: the bytes that the result holds, as the capacity of its arrays, and `heap_per_source_byte`.
- `tokens` (with `Eof`), `comments` (not doc comments) and `errors`.
- `allocated`, `allocs`: all heap that one call asks for, counted by the runtime, including what it frees.

Compare with `rustc_ref` on `common.roze`, where both read the same language:

| Mode | More work than `lexer.lex` | Less |
|---|---|---|
| `lex` | | Stores nothing, knows no keywords and no compound operators, checks no escapes |
| `stream` | Interns names and literals, matches brackets into trees, keeps an end for every token | Drops comments. The UTF-8 was checked before the clock started |

The corpora repeat the same 21 files, which branch predictors like, in both lexers.
Blood checks array bounds like Rust. It also checks overflow, which rustc ships without, except in
the block loop (`@overflow(wrap)`), whose bit tricks wrap on purpose.
Run nothing else meanwhile: on a shared machine the same binary can take 1.5 times as long.
