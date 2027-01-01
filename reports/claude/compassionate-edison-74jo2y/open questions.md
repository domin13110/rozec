# Open questions

Each one says what the code does until Domin decides.

## Phase 1: lexer

1. **Braces as text in a template.** RULES.md doesn't say how to write `{` itself. Rust's `format!` doubles
   it (`{{`), Luau escapes it (`\{`). *Now:* `{{` and `}}`, as "anything else follows Rust". `\{`, `\}` and a
   single `}` are errors. A hole that starts with a block needs a space: `` `{ {1} }` ``.
2. **A backtick as text in a template.** *Now:* `` \` ``, next to Rust's other escapes. Only in templates.
3. **Format specs.** Only `{agent:?}` is in the rules. *Now:* the lexer gives `:` and `?` as normal tokens, so
   the parser decides which others exist. `{agent:#?}` lexes too.
4. **Names outside ASCII** (`naïve`). Rust allows them, Luau doesn't. *Now:* an error.
5. **`--`** is always a Luau comment and an error, as in comments.roze. So Rust's `--x` (minus twice) has to be
   `-(-x)`.
6. **`#`** that doesn't start `#[`, `#!` or the `#?` of a format spec is an error and the rest of the line is
   taken for a comment.
7. **`#!/usr/bin/...`** on the first line is skipped, like in Rust. It isn't in `comments`, so the Luau
   wouldn't have it.
8. **`r#type`** (raw names) works like in Rust. Should it exist?
9. **A lone `\r`** inside a string or doc comment is an error in rustc. *Now:* allowed.
