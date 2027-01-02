# rozec: notes for the next session

`rozec` compiles **Rozette** (a Rust-like language, files end in `.roze`) to Luau, for Roblox and standalone Luau. It is written in
**Blood**. Read this first, then the comment at the top of the file you are going to change: those have the details.

## Where it stands

| Step | State |
|---|---|
| Lexer, names, syntax tree, parser | Done, reviewed, tested |
| Name resolution (`use`, `pub`, folders, Scripts) | **Next.** Nothing is there yet |
| Type checker | Not started |
| Luau output, command line, error texts | Not started. There is no `main` but those in `bench/` |

What the parser leaves to later steps is at the end of `reports/claude/compassionate-edison-74jo2y/summary.md`. Other reports there:
`open questions.md` (32 questions about the language, each with what the code does until Domin decides), `handoff.md` (speed: what was
tried, with numbers), `code review.md` (readability and packing, with what is done and what isn't).

What the language is: `research/RULES.md` (rules, and "Not in Rozette"), `research/COMPILER.md` (how each thing is compiled; section 13 lists
every error), `research/langauge_examples/*.roze` (real programs, with the errors under ERRORS and the expected Luau at the end).
`research/skills/SKILL.md` is about writing Rozette, **not Blood**. Anything they don't cover follows Rust.

## Rules from the owner

- No `str` where an enum, id or token number does it. Errors are codes, and text is only made where it is shown.
- Data as thin as possible. But pack only what is stored many times, keep the bits in one file, and say what it saves.
- Each step is one namespace in its own folder, without chains of imports.
- Correctness comes before speed. The target is 10 times better than rustc in time and memory.
- rustc is the reference for how things work.

## Commands

```sh
export PATH="$HOME/.blood/bin:$PATH"       # Blood 0.0.30, from github.com/anomalyco/blood; needs Clang 16 or newer
blood check && blood lint                  # lint ends with 1 because of `unwired_export`: functions that only later steps will call
blood test --release                       # all 86, a few seconds
blood test --release --seeds 1000:200 -k random    # other random input. Do this after every change of the lexer or parser
blood run --release bench.parser.main      # needs the corpus, see bench/rustc_ref/README.md
blood guide                                # the language itself
```

Run benchmarks alone, and compare old and new in turns: this kind of machine varies by 5%, sometimes by half. Look for processes called
`cohort.bin` if it gets slow: a test that never ends goes on after `blood test` is killed.

## From source to tree

```blood
let table = names.Names.new()                       // one for all files of a compilation. Don't call it `names`
let tokens = lexer.lex(src)                         // src: [u8]. Never fails, see tokens.errors
let parsed = parser.parse(src, tokens, mut table)?  // only fails for more than 2^24 tokens
let tree: view ast.Tree = parsed.tree               // always of the whole file, also when parsed.errors has some
for id in tree.items(tree.get(tree.root()).stmts) {
    match tree.get(id) {
        .Item(item) => match tree.get(item) {
            .Fn { name, params, body, .. } => { let text: [u8] = table.text(name) }
            _ => {}
        }
        _ => {}
    }
}
```

Places are **token numbers** everywhere after the lexer. To get bytes: `tokens.start(i)` and `tokens.end(src, i)`. For a node:
`tree.span(id)` gives the first and last token, and `skip` and `take` for tokens that the grammar split, such as `>>`. `tree.token(id)` is the one
token to point at.

## lexer/

| File | What |
|---|---|
| `lex.blood` | `lex`. `State.lex_blocks` handles 64 bytes at a time with SIMD: `block_masks` classifies bytes, `find_tokens` gives a bit for each token, `push_simple` adds those without rules of their own. `State.token` lexes one token of any kind and handles the rest |
| `scan.blood` | `*_end` functions: where one token ends, and what is wrong with it. Used for lexing and again by `Tokens.end` |
| `starts.blood` | `Starts`: where tokens start, in 2 bytes each |
| `kind.blood` | `Kind`, and `fixed_kind`: a perfect hash from text to keyword or punctuation |
| `error.blood` | `Error { start, end, code }`, in **bytes**, unlike those of the parser |

`Tokens` has `kinds` (1 byte each, the last is `Eof`), `starts`, `comments` (offsets; they aren't tokens) and `errors`. Ends aren't stored. `///` and `//!` are
tokens. A template is `Template`, or `TemplateHead`, `TemplateMiddle`.. and `TemplateTail` with the tokens of the holes between them.

`starts.at(i)` is a binary search over 64 KB pages. `starts.next(i, mut page)` is the fast one, only for going forward.

## names/

`Names.add(src, at) -> Name` gives the name at `at` its id, a `u32`. The same text always has the same id. `names.text(name)` goes back.
`Word` in `words.blood` lists the names that the rules know (`Vec`, `i32`, `derive`): `name.word()` and `Word.Vec.name()` turn one into the other. At most 64 of them.

Inside, a name of up to 15 bytes is a 16-byte head, compared at once. Longer ones have a tag, start, length and hash there. Only the functions
next to the table in `names.blood` know the layout. `names.take()` moves the table out for a while: what is left can't be used.

## ast/

`Tree` is two arrays. A `Row` is 8 bytes: kind, main token, and `data`. What doesn't fit in `data` is in `extra`. Nodes are in **postorder**, so the last child is
always the row before its parent and needs no link, and children have lower numbers than their parent.

| File | What |
|---|---|
| `tree.blood` | Reading. Start here |
| `build.blood` | `Builder`, for the parser. `many` stores every node that is a list |
| `layout.blood` | The bits of a `Row` and of first words. The only file that shifts |
| `kind.blood` | `Kind`, and `SHAPES`: one table with how each kind is stored. `walk` and `span` go by that |
| `expr`, `pat`, `type`, `path`, `item.blood` | The enums, how they are read (`impl View`), and the `Builder` functions that make them. Statements, attributes and `use` are in `item` |
| `span.blood` | `Tree.span` |

- `Id<Expr>` is a node that is an expression, and `tree.get(id)` gives an `Expr` to match on. Ids are 4 bytes: store those, never what `get` gives.
- `List<T>` is some children: `tree.items(list)`, `tree.at(list, i)`, `list.len`. Only valid for its tree.
- `id.index()` goes from 0 to `tree.len()`. **For types or anything else about nodes, make a `Vec` with that index**, not fields in the tree.
- `tree.walk(id)` gives a node and all inside it in source order, `tree.all()` every node, children first and much faster. Both give `Id<Node>`: `get` says what it is.
- `tree.attributes(id)` for the attributes of an item, field or variant. `tree.get` skips them.
- A path as an expression, type or pattern is the same node. A `Block`'s `value` is its last expression without `;`.
- Anything broken is an `Error` variant. There is always an error in the lexer or parser for it, so later steps stay quiet about it.

To add a node: a `Kind`, its `Shape`, the enum variant, a case in `read`, a `Builder` function, and a case in `random_tests.blood`, which builds and reads every kind.

## parser/

Recursive descent, a file for each part of the syntax. One `Parser` is passed as `mut p`. Functions are named after what they parse, take everything that belongs to it, and **always
give a node**.

- `p.kind` is the next token, `bump` takes it and gives its number, `advance` takes it, `eat` takes it if it is that kind. `peek` looks one further. `kind_at(p, token)` is the real kind of any token.
- `bump_first` takes one byte of a token such as `>>`. The rest is then in `p.kind`, and `is_split` is true.
- `name` takes a name, `word` only gives its id.
- `depth` goes up by one for each level. `enter` checks it. Chains such as `a + b + c` are loops here but deep in the tree: `p.deepest` and `wrap` count those. At most `MAX_DEPTH`, 500.
- `Rules` is what an expression can be because of where it is: no struct before a `{`, `let` only in conditions, two statements on a line.
- Expressions: `expr` -> `binary` (one strength up) -> `prefix` -> `primary`, then `suffixes` (`.a`, `()`, `[]`, `?`) and `operators`.

**Mistakes**
- `report`: clear but wrong, such as `async`. Goes on.
- `report_new`: the same, unless an error before explains it (`note_failure`).
- `give_up`: the token doesn't fit. Now `p.lost`, and `p.kind` is `Eof`, so every function ends by itself. `skip(stop)` then looks for a place to go on. Lists, conditions and statements call it.
- Every token has to end up in a statement or in the range of an error. `sound` in `robust_tests.blood` checks that and more.
- Errors about types such as `Box` are dropped at the end if the file has its own, see `own_types`.

To add a mistake: a code in `error.blood`, `report` it, and a case in `error_tests.blood` with its tokens.

## Tests

- `rustc_shapes.txt`: 1,044 random sources with the tree that rustc makes of them. `rustc_ref shapes FILE` writes it.
- `shape_tests.blood` has `shape_of`, which writes a tree as text with brackets. Handy for looking at one.
- `robust_tests.blood`: whatever the source is, the tree is whole and it takes linear time.
- **After refactoring the parser**, compare old and new: a small program that prints `shape_of` and the errors for many broken sources, built from both versions. That
  finds what the tests don't. Print the trees of broken sources too.
- If a random test fails, cut pieces out of the source for as long as it still fails.

## Blood, as it turned out

- Parameters are borrowed. `mut` passes something to change, `move` gives it away, and a struct that holds a borrow says `view`.
- A `priv` function is visible in the whole namespace, but a `priv` **method** only in its own file.
- A test takes no `fails`, just use `?`. Files in a test need `provide { std.sys.Host } { .. }`.
- `"..."` has holes: `"${x}"`. `std.bytes.of_str(text)` gives the bytes of a `str`, `b"..."` is bytes already.
- An array length can't be a constant. Arithmetic traps when it overflows, except under `@overflow(wrap)`.
- `@repr(packed)` isn't there, and fields are put in the best order by themselves.
- A `match` guard with `is` on an enum with a payload can be refused ("moved on one branch"). Use an `if`.
