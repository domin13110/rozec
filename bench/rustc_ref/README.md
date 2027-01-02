# rustc reference

Measures the *shipped* rustc lexer and parser (`rustc_private`, so the PGO/LTO build that
users run) on corpora that rozec also reads. Needs `rustup component add rustc-dev llvm-tools`.

    RUSTC_BOOTSTRAP=1 cargo build --release
    export LD_LIBRARY_PATH=$(rustc --print sysroot)/lib
    target/release/rustc_ref gen ../../research/langauge_examples ../corpus $(rustc --print sysroot)/lib/rustlib/rustc-src/rust/compiler
    target/release/rustc_ref lex|stream|parse|walk|count FILE [iterations]

- `gen` writes `real.roze` (the examples as they are, repeated) and `common.roze` (the same code
  reduced to syntax that rustc also accepts: no Luau block comments, backtick strings turned into
  `"..."`, each file wrapped in a `fn`). It also writes `rust.rs`:
  12 MB of rustc's own source, which unlike the others doesn't repeat itself. `lex` and `stream` take it.
  `varied.roze` is for `parse`: 6 MB of the same source, changed to what both languages have (`varied.rs`). Types get
  the names of Rozette, macros become calls, and lifetimes and attributes go. What still has something that Rozette doesn't
  have, such as `unsafe fn`, is left out.
- `lex`: `rustc_lexer::tokenize` alone. Stores nothing, classifies no keywords, interns nothing.
- `stream`: `rustc_parse` lexing into token trees, with interning.
- `parse`: source text to `ast::Crate` (includes lexing).
- `walk`: parses, but times only `rustc_ast`'s own visitor over the whole tree, which adds 1 for every node.
  `tree.rs` lists what a node is.
- `count`: prints how many nodes there are of each kind and list length.
- `shapes FILE`: not a measurement. For every source in the file, one on each line, writes what rustc's tree of it is as text. `parser/rustc_shapes.txt`
  is made with it, and a test compares rozec's trees with that: to add a source, put it on a line of its own and run `rustc_ref shapes` again.
- `stream` and `parse` don't time `SourceFile::new`, which hashes the source (MD5) and finds its lines. That
  is about 11 ms and 1 MB on `common.roze`, and rozec doesn't do it.
- Memory is the change in live glibc heap bytes (`mallinfo2`) while the result is still held. For
  `parse`, `heap` is the AST after the parser and its tokens are dropped; `heap_with_tokens` is before.
  `tree` is the part of `heap` that is really the tree, measured by dropping it. `tokens_in_tree` are tokens
  that a `#[derive]` keeps alive through the tree: with one, those of the whole file. The rest is names and long spans.
  It includes what malloc adds to each block.
- Time is the minimum and the median over the iterations.
