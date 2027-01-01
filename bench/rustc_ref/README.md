# rustc reference

Measures the *shipped* rustc lexer and parser (`rustc_private`, so the PGO/LTO build that
users run) on corpora that rozec also reads. Needs `rustup component add rustc-dev llvm-tools`.

    RUSTC_BOOTSTRAP=1 cargo build --release
    export LD_LIBRARY_PATH=$(rustc --print sysroot)/lib
    target/release/rustc_ref gen ../../research/langauge_examples ../corpus
    target/release/rustc_ref lex|stream|parse FILE [iterations]

- `gen` writes `real.roze` (the examples as they are, repeated) and `common.roze` (the same code
  reduced to syntax that rustc also accepts: no Luau block comments, backtick strings turned into
  `"..."`, each file wrapped in a `fn`). Only `common.roze` is valid for `stream` and `parse`.
- `lex`: `rustc_lexer::tokenize` alone. Stores nothing, classifies no keywords, interns nothing.
- `stream`: `rustc_parse` lexing into token trees, with interning.
- `parse`: source text to `ast::Crate` (includes lexing).
- Memory is the change in live glibc heap bytes (`mallinfo2`) while the result is still held. For
  `parse`, `heap` is the AST after the parser and its tokens are dropped; `heap_with_tokens` is before.
- Time is the minimum and the median over the iterations.
