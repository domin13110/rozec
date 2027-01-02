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

## Phase 2: syntax tree

10. **`pub let`.** modules.roze only rejects `pub let mut`, so `pub let sold = 0;` seems to exist. *Now:* a `let` can
    have a visibility.
11. **`pub(super)`, `pub(self)` and `pub(in path)`.** *Now:* the tree has the first two next to `pub(crate)`.
    `pub(in path)` has to be an error, as there is no place for the path.
12. **Attributes and `///`** on statements, expressions, parameters and match arms, which Rust allows in part. *Now:* only
    on items, fields and variants. Elsewhere they have to be an error.
13. **Enum numbers** (`Common = 1`). Without `as` nothing can read them. *Now:* no place in the tree, so an error.
14. **`const` type parameters** (`<const N: number>`) and numbers as type arguments. *Now:* no place in the tree, so an error.
    Text is a type argument, for `Index<"name", str>`.
15. **The type `!`** for a function that never returns. *Now:* in the tree, as in Rust.
16. **`{value:.2}` and other formats**, see question 3. *Now:* `?` and `#?` have names of their own, and any other
    is kept as its tokens, so that `.2` can be added later.
17. **Names in function types**, `fn(player: Player)`. Rust allows them, and Luau has them too. *Now:* kept.
18. **A file can have at most 16,777,216 tokens** (2^24), which is at least 16 MB of code. More is an error.
19. **Types as values in `-> const { ... }`.** COMPILER.md has `return dyn Instance;` there. *Now:* a type that can't be read as an
    expression is one of its own in the tree, and the type checker should only allow it in such a block. A name is a
    path, and `[Part]` or `(A, B)` is a list or tuple there. `Option<Part>` without `::` reads as a comparison, as in Rust.
    Should it work?
20. **A broken statement at the end of a block** counts as its value, so that nobody also reports a missing value.

## Phase 3: parser

21. **`map[0]`.** COMPILER.md has `list[0]` as an error, but 0 is a normal key of a `HashMap<number, V>`, and only types can tell the
    two apart. *Now:* the parser accepts every `a[0]`, and the type checker has to report it for a list. `tuple.0` is an error of the
    parser.
22. **Own types with the names of Rust's**, such as `struct Box { .. }`, which makes sense in a game. RULES.md says that `Box` doesn't
    exist, not that it can't. *Now:* `Box`, `Rc`, `Arc`, `RefCell`, `Mutex`, `Vec`, `String`, `Fn`, `FnMut` and `FnOnce` are an error as a type or
    in front of `::`, unless the file defines one, names it in a `use` that isn't from `std`, or has a `use a::*`. In that last case only name
    resolution can say that there is no such type. `i32` and the other numbers, and `char`, are always an error. `&Option<T>` is too, also with
    an own `Option`.
23. **Words that Rust reserves and Luau doesn't**, such as `box`, `final`, `type` and `match`. *Now:* an error as a name, also after a dot.
    `part.r#type` works.
24. **Type arguments without `::`** in a value, `Stack<str>::new()`. *Now:* an error, as in Rust, which needs `Stack::<str>::new()`.
25. **`&&` or a `}` at the end of the value of a `let ... else`.** *Now:* an error, as in Rust: `let a = (b && c) else { .. }`.
26. **Nesting** of more than 500 levels is an error, also in chains: `a + a + ...` with over 500 parts. Luau's own parser stops at 1,000.
27. **Unknown attributes**, such as `#[inline]`, and a `bridge` with other settings than `paste_name`. *Now:* the parser accepts them. Should
    they be an error in a later phase?
28. **`pub let` in a function.** *Now:* an error, as nobody outside can use it.
29. **Lines without a `;` at the end of a file.** *Now:* fine for the last expression, like at the end of a block.
30. **One syntax error for each line** of a statement. What comes after a mistake on the same line is often only wrong because of it. *Now:* a second
    mistake on that line shows up after the first is fixed.
31. **`#[test]` with anything below it** gives only the error for the attribute. A `mod` under `#[cfg(test)]` is left out without a second error.
32. **`where <T>::Item: A`.** rustc keeps a `<` right after `where` for later and wants `where (<T>::Item): A`. The same goes for
    `for <T>::A in b`. *Now:* both are accepted, as there is nothing else that they could mean here.
