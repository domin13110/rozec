# Code review: readability and struct packing

Three reviews of commit b540683, by one agent each, one after the other. They only reviewed. **Done since then:** of the lexer and names 1, 2, 3, 5 (a comment), 11, 18, 20 to 23 and the `Starts` type; of the syntax tree 1 to 5 (without `open`), 7 (a comment), 10 and 12; of the
parser 1 to 8 (without mixing `eat` more), 11 (`Rules`), and the limit of 64 words. The rest is open. Line numbers are those of b540683.
The orchestrator checked a sample of the findings against the code, but repeated none of the measurements. `<scratch>` was a temporary folder that is not kept.

## Review of `lexer/` and `names/` at b540683: readability and memory layout

Nothing in the repository was changed; `git status` is clean. Experiments are copies in `<scratch>/review_lexer/{a..f}`.

**Short version**
- No struct or enum is packed inside a single value. There are no bit fields and no tags in spare bits of a struct.
- The packing is in how arrays are stored. Three cases matter: `Tokens` (split arrays, 16-bit offsets), `Names.heads` (hand-encoded 16-byte records with a tag byte), and `Table.kinds` (doubled, so bigger on purpose).
- All three pay for themselves in measurements. The first two leak into code that shouldn't know about them, and fixing that is my main advice.
- `scan.blood`, `error.blood` and `words.blood` read well. The hard parts are `lex_blocks`, `half_masks` and the class tables, `State.token`, and the encoding in `names.blood`.

How I measured: `size_of`, `align_of` and `offset_of` in a probe test. Timings are release builds with the repo's own benches, pinned to one core, each bench's fastest of 200, best of 3 or 7 process runs, on a shared VM. Treat differences under about 5% as noise. "M" is measured, "R" is reasoned.

---

### 1. Readability, most important first

#### lexer/lex.blood

**1. Lines 515-578, `lex_blocks`: one 60-line function does four jobs.** It finds token starts with bit tricks, emits tokens, handles specials, and resumes.
- `after` is a bit mask at 534 and a source position at 566. `next`, `end`, `live` and `open` say little.
- Three tricks have no comment:
  - 548, `(x & x.wrapping_neg()) - 1`, relies on wrapping to all ones when there is no special.
  - 557, `(inside >> bit) >> 1`, is two shifts because a shift by 64 isn't possible.
  - 539, `64 - (~open).leading_zeros()`, is "where the last possibly unfinished token starts".
- I would split it into:
  ```
  struct Found { starts, inside, numbers, special, end }
  fn find_tokens(m: Masks) -> Found
  fn below_lowest(mask: u64) -> u64          // "all bits when mask is 0"
  fn State.push_simple(mut s, src, at, found, which)
  ```
  The main loop is then about 30 lines, and 566 becomes `let resume = ...`.
- **M:** I wrote this together with finding 2 (copy `f`). All 23 lexer tests pass and speed is the same: varied 5.23 vs 5.24 ms, real 4.18 vs 4.19, common 2.84 vs 2.83.

**2. Lines 459-481, `half_masks`: `std.simd.u8x32.splat(...)` hides the rules.** The `pairs` and `specials` expressions are three-line ORs of unnamed conditions. Two small helpers, `bytes_of(c)` and `in_any(classes, bits)`, let each rule have a name:
```
let with_eq = in_any(pair, BEFORE_EQ) & (next == bytes_of('='))
let with_same = in_any(pair, DOUBLES) & doubled
let arrow = in_any(pair, BEFORE_GT) & (next == bytes_of('>'))
```
No speed cost (measured with finding 1).

**3. Lines 389-448, class tables: the bits are bare numbers that other constants add up by hand.**
- `IS_WORD = 15` means rows 1+2+4+8, `BEFORE_EQ = 7` means 1+2+4, `DOUBLES = 56` means 8+16+32. A reader must do the sums, and adding a row can silently break them.
- Name the single bits and write `IS_WORD = DIGITS | A_TO_O | P_TO_Z | UNDERSCORE`.
- The hex sets (`low: 0xAC62`) can't be checked by eye. Better: build the tables from the characters, or add a test that computes membership for all 256 bytes and compares it with the comment's characters.

**4. Lines 205-291, `State.token`: 87 lines where match arms either return or fall through to `punctuation`.**
- Nothing says that falling through means "also push this as punctuation". `{` and `}` adjust the hole count, `#` may go either way.
- Put one line above the match: "An arm that doesn't return is plain punctuation, which is pushed below."
- Move the `#` arm (261-279) to `State.hash` and the brace bookkeeping to `State.close_brace`.
- `end` is also declared twice in the same scope, at 282 and 287.

**5. Line 274, `s.len += 1`: brings back a token that `take_word` dropped.** It works only because the dropped values are still in the arrays. Make `take_word` a pure question, `word_before(src, at) -> Option<u64>`, and drop the token (`s.len -= 1`) only where it is really used.

**6. Lines 71-82 and 141-151: `State` repeats all five fields of `Tokens`** and `finish` copies them across. `State { out: Tokens, len, src_len, holes }` says what it is. The doc on `kinds` ("Filled up to `len`") also covers `lows`, but doesn't say so.

**7. Lines 143 and 166-172: magic numbers.**
- `1024`, `8192`, `left / 4`, `* 33 / 32` and `/ 8` have no explanation.
- The `s.len / 8 + BLOCK` in `finish` is the same slack rule as in `grow`, which nobody can see. Give it one name, such as `slack(len)`, and comment the 33/32 as "3% more than the average so far".
- `resize` shrinks too; its doc could say so.

**8. Lines 48-63, `Tokens.end`.**
- `known` is a throwaway error list. Call it `ignored` and say that these errors were already reported.
- `.Int` passes `tuple_index = true`, but that parameter is documented as "right after a `.`" (scan.blood:104). Here it means "we know there is no fraction". Rename it `whole` or `int_only`.

**9. Line 66, `Tokens.comment_end(src, start)`:** sits on `Tokens` but takes no `Tokens`, and shares its name with the private `comment_end` in scan.blood:345, which returns a pair. Make it a free `pub fn end_of_comment(src, start)`.
- `blood lint` also reports that no production code calls it. Outside tests and benches, nothing reads `Tokens.comments` either (M, grep).

**10. Line 325:** a three-way nested `if` on 131 columns. `match (first, opens) { ... }` with four rows reads as a table, if Blood accepts a tuple there (not tried).

**11. Line 29, `start`:** `low` and `high` are binary-search bounds, in a function about the low 16 bits and the high bits of an offset. Use `from` and `to`, or split out `page_of(i)`.

#### lexer/scan.blood

**12. Lines 1-3:** the header says "each function" starts at a token's first byte and adds errors. That isn't true of `is`, `byte_at`, `high_space`, `char_len`, `is_raw`, `first_bytes` and others. Say "the `*_end` functions", or move the byte helpers to `bytes.blood`.

**13. Lines 361-371, `punctuation`:** a loop with a three-part exit and a comment that is hard to parse ("A NUL has to be one").
- The last line, `(longest, .Unknown)`, can't be reached, because `end == longest` always returns (R).
- Write it as: start with `end = start + 1`; `while end < longest && extends(src, start, end) { end += 1 }`; return once.

**14. Lines 351 and 356:** two nearly identical one-liners of 133 and 144 columns. Use `doc_kind(marker, c, next)`, or put the branches on separate lines.

**15. Line 107 (140 columns):** the base chain returns 10 in two places. Use `fn base_of(src, start)` with a `match` on the second byte.

**16. Line 254:** eight conditions in one boolean. Split into `shape_ok` and `is_character`; the reference lexer already does this (reference_tests.blood:63-64) and reads better.

**17. Names that are too short or overloaded.**
- `is(c, WORD)`, `add(mut errors, ...)`, and `HIGH` (non-ASCII here, but the high half of a byte in lex.blood).
- I'd write `in_class`, `report` and `NON_ASCII`.

#### lexer/kind.blood

**18. Lines 266-271:** the doc for the whole hash table is attached to `SLOT_BITS`. Put it on `Table`.
- `512` and `1024` have to stay literals: Blood refuses a constant as an array length (M, I tried it). Comment that they are `SLOTS` and `2 * SLOTS`.

**19. Lines 282-285** repeat `first_bytes` from scan.blood:81. Call that function if it works in a const (not tried).

#### names/names.blood

**20. Lines 12-14, 67-69, 148-150, 154, 173: the record layout exists only in prose, and its offsets are typed by hand in four places** (`at`, `at + 4`, `at + 8`, `at + SHORT`).
- `SHORT` means both "longest short name" and "position of the tag byte". This is the hardest thing in `names/` to read.
- Keep the bytes, but give them one owner:
  ```
  is_long(names, head) -> bool
  long_start / long_len / long_hash(names, head)
  long_head(start, len, hash) -> simd<u8, 16>     // the only writer
  priv const TAG: u64 = 15
  ```

**21. Lines 91, 152 and 171: a slot holds `id + 1`, called `found`, then `head`, then `i`.** Call it `head_number` everywhere and add `name_of(head_number)`.

**22. Line 103, `^ 0x1FFFF` has no comment.** It flips the 16 lane bits and adds a 17th, so that a full vector gives 16. One line would do.

**23. `KEEP` and `build_keep` exist twice with different meanings:** a mask indexed by length (lex.blood:501) and a sliding window read at `HEAD - len` (names.blood:36). Hide the second behind `first_bytes_of(bytes, len)`; the `load(KEEP, HEAD - len)` idiom appears twice.

**24. Line 56, `Names.take`:** leaves a table with no slots. **M:** calling `add` on it traps. The comment warns, but the name doesn't; `take_for_parsing`, or leaving behind a valid empty table, is safer.

**25. Ten lines are 121 to 161 columns wide** (12, 17, 30, 55, 56, 83, 111, 150, 154, 173), while `lexer/` mostly wraps at 100. Wrap 111, 154 and 173 first.

#### Tests
- lexer_tests.blood:97: `clean(...) == false` is a near-copy of the next line with one `0xff_u` added. Write it as its own "a suffix is an error" check.
- lexer_tests.blood:319-321: `allocated` holds a start value, then a difference. Use `before`.
- reference_tests.blood:207-408: `ref_lex` is one 200-line function. That is acceptable for an independent oracle, but splitting out strings, templates and quotes would make it easier to trust.
- lexer_tests.blood:59: "sizes stay as they are" leaves out `State` and `Table`. That is fine, since there is only one of each.

---

### 2. Every struct and enum (sizes and offsets all measured)

Blood reorders fields by itself, so declaration order doesn't cause padding. `Vec` is 24 bytes.

| Type | Size / align | Fields at offset | Padding | Packed? |
|---|---|---|---|---|
| `Kind` | 1 / 1 | tag | 0 | No, plain enum. `Option<Kind>` is also 1 |
| `Error.Code` | 1 / 1 | tag | 0 | No. `Option` is also 1 |
| `Error` | 12 / 4 | start 0, end 4, code 8 | 3 at the end | No |
| `Tokens` | 120 / 8 | kinds 0, lows 24, pages 48, comments 72, errors 96 | 0 | **Contents yes**: split arrays, offsets cut to 16 bits |
| `State` | 160 / 8 | kinds 0, lows 24, pages 48, comments 72, errors 96, holes 120, len 144, src_len 152 | 0 | Same contents |
| `Hole` | 8 / 4 | template 0, braces 4 | 0 | No |
| `Masks` | 48 / 8 | six `u64`, every 8 | 0 | Bit sets, one bit per byte of source |
| `Class` | 6 / 2 | low 0, high 2, bit 4 | 1 at the end | Bit sets, only to build tables |
| `Fixed` | 32 / 8 | text 0, kind 24 | 7 at the end | No. 105 of them = 3,360 bytes, used to build the table |
| `Table` | 5,120 / 8 | texts 0, kinds 4096 | 0 | The opposite: doubled |
| `Name` | 4 / 4 | id 0 | 0 | No. `Option<Name>` is 8 |
| `Names` | 72 / 8 | heads 0, long 24, slots 48 | 0 | **Contents yes**: 16-byte records with a tag byte |
| `Word` | 1 / 1 | tag | 0 | No. `Option<Word>` is also 1 |
| Tests: `Seen` | 12 / 4 | start 0, end 4, kind 8 | 3 | No |
| Tests: `Reference` | 72 / 8 | tokens 0, comments 24, errors 48 | 0 | No |
| Tests: `RefHole` | 16 / 8 | template 0, braces 8 | 0 | No |
| Tests: `Wrong` | 32 / 8 | src 0, start 16, end 20, code 24 | 7 | No |

**Padding worth removing: none (R).** `Error`'s 3 bytes could only go by cutting `end` to a 24-bit length, and correct files have no errors. `Option<Name>` at 8 is the one doubled type; `Word.Missing` already serves as "no name", so arrays needn't store it.

---

### 3. The packed ones

#### A. `Tokens`: `kinds` (1 byte), `lows` (2 bytes), `pages`

There are two separate decisions here.

**A1. Kinds and starts in separate arrays. Verdict: keep, clearly.**
- For: 3 bytes per token; a `{kind, u32}` struct would be 8 with 3 of them padding (R). The parser looks ahead on kinds alone, 64 to a cache line.
- Against: two arrays to keep the same length, and no `Token` value to print or pass around. That cost is small.

**A2. Starts as `u16` plus a page list, instead of `Vec<u32>`.** I built the plain version (copy `b`); all 30 lexer and names tests pass.

| M | varied | real | common |
|---|---|---|---|
| Token heap, packed → plain | 2.95 → 4.87 MB | 2.68 → 4.11 | 1.94 → 3.06 |
| Tree + tokens + names, packed → plain | 9.99 → 11.91 MB | 7.24 → 8.68 | 5.58 → 6.70 |
| `parse` time, packed → plain | 17.77 → 18.02 ms | 10.48 → 10.15 | 7.82 → 7.42 |

- **For:** the plain version holds about 20% more in total, for as long as the tree is used. Packing costs no clear time (the plain one is 1% slower to 5% faster).
- **Against:**
  - It costs 33 lines in `lex.blood`: a binary search in `start`, `turn_pages`, the page walk in `last_start`, and a special case for blocks that cross 64 KB.
  - It leaks out. `next_start` needs a `mut page` that `Parser` and the bench carry around. `lows` and `pages` are `pub`, so reading `lows[i]` as an offset compiles, and is wrong only in files over 64 KB. That is a bug nobody sees in small tests.
  - For one file the gain is tiny: at varied's density, a 30 KB script has about 4,300 tokens, so it saves about 9 KB (R).
  - `comments` still uses full `u32`s, so the rule isn't even uniform.
- **Verdict: keep, but hide it.** Put it in its own type, `Starts { priv lows, priv pages }`, with `push`, `get`, `next` and `last`, in its own file. Add `Tokens.heap()`, which also replaces the copied `held` functions in both benches. Then only the 64 KB check stays in `lex_blocks`.
- If memory for whole projects isn't a goal, choose `Vec<u32>`. It is the simpler code at the same speed, and this is the closest call in the review.

#### B. `Names.heads`: 16-byte records in a `Vec<u8>`

A short name (up to 15 bytes) is stored inline, zero-padded. A longer one stores start, length and hash, with 255 in the last byte as the tag. I built the plain version (copy `c`): `Entry { start, len, hash }` of 12 bytes, all text in one array. All names tests pass and it is 35 lines shorter.

| M | varied | real | common |
|---|---|---|---|
| `stream` time, packed → plain | 10.06 → 12.97 ms | 6.27 → 7.02 | 4.47 → 5.08 |
| `parse` time, packed → plain | 17.77 → 20.29 ms | 10.48 → 11.07 | 7.82 → 8.19 |
| Table heap, packed → plain | 1.31 → 1.44 MB | 16.5 → 16.4 KB | 66 → 90 KB |

- **For:** one 16-byte compare decides a lookup, without a loop or a second memory access. About 92 to 99% of name uses are short (M, a rough regex count over the corpus). `parse` is 5 to 14% faster with the packed form, and it isn't bigger.
- **Against:** it is a hand-made union. The compiler checks neither offsets nor tag, and two encodings mean two search loops. It relies on 255 never being in a name, and on zero never being inside one. My plain version is untuned, so the real gap may be smaller.
- **Verdict: keep.** This is packing for speed, not for memory. Apply finding 20 so that the layout lives in one place.

**`slots`, at most a quarter full (unpacked on purpose).** Filling to a half (copy `d`) saves 20 to 25% of the table: varied 1.31 → 1.05 MB. But `stream` is 7% slower on varied, and the test "names that differ in one or two bytes are spread out" fails (2280 detours, the limit is 338). The simple hash needs the room. **Verdict: keep a quarter**, and say this in the comment at line 17. On varied the whole table costs about 58 bytes per different name.

#### C. `Table.kinds`: 1,024 entries for 512 slots

- **For:** the second half is all `Ident`, so a failed lookup is an addition and not a branch. **M:** with 512 entries and a plain `if` (copy `e`, tests pass), `lex` on varied goes from 5.24 to 7.17 ms, 37% slower. On the repetitive files it gets 6 to 9% faster, because the branch predictor learns them.
- **Against:** 512 extra bytes, and an odd index expression. `varied` is the realistic file, so the trade is right.
- **Verdict: keep.** Put the 37% in the comment, or someone will "simplify" it after testing on `common.roze`.
- `texts: [u64; 512]` also holds each token's text as a number. **Keep:** every fixed token fits in 8 bytes, and it makes the comparison a single instruction (R).

#### D. `Masks` and `Class`: bit sets

- **For:** `Masks` is what SIMD produces, and the token search is arithmetic on whole masks. Arrays of `bool` would be 64 bytes each and need loops (R). One `Masks` exists at a time.
- **Against:** hard to read and to debug.
- **Verdict:** keep `Masks`; the readability fix is findings 1 and 2. `Class` only exists while compiling, so its packing saves nothing at run time. The hex there is purely a readability cost, so fix it with finding 3.

#### E. Small offsets in `Hole`, `Error`, `comments`, `pages`

These are `u32` offsets instead of `u64`, guarded by the `TooLong` check at lex.blood:95. That halves them, at the cost of `.to_u32()` and `.to_u64()` in many lines. **Verdict: keep.** For `Hole` alone it doesn't matter, as only open template holes are stored.

---

### 4. What I would do, in order
1. Hide the 16-bit starts in a `Starts` type, and make `lows` and `pages` private.
2. Give the `Names` record one reader and one writer (finding 20).
3. Split `lex_blocks` and name the SIMD conditions (findings 1 and 2; already tried, no slowdown).
4. Name the class bits (finding 3).
5. Write the measured reasons next to the doubled `kinds` and the quarter-full `slots`.

I found no correctness bug, but I wasn't hunting for them. The full debug test suite was not run; I ran the lexer and names tests in release mode on the modified copies, as stated above.

## Review of the syntax tree (`ast/`, commit b540683)

**Verdict**
- **Memory: keep the packing.** The tree holds 11.0 to 11.4 bytes per node. Each packing is worth its cost, but the 8-byte `Row` buys memory, not speed: unpacked, it takes 35 to 38% more memory and reads 2 to 13% faster.
- **Readability: the public side is good, the private side is hard.** `tree.get(id)` and the enums are clear. Inside, a reader has to keep unnamed bit layouts, reversed indexes and reused words (`first`, `part`, `at`, `word`) in mind. Most of that can be fixed without touching the layout.

**How I checked**
- "Measured" means run here with `blood` 0.0.30. Timings are `bench.parser` in release, 200 passes per run, the minimum over 6 or 8 interleaved rounds. Differences under about 4% are noise: a variant with unchanged reading code still differed by 3.4%.
- I built variants in scratch copies. All 14 `ast` tests pass in each, after updating the size assertions where a size changes on purpose.
- The repository is unchanged, and every process I started has ended.
- `research/skills/SKILL.md` describes Rozette, not Blood. I used `blood guide` for Blood.

### Readability findings

#### Worth doing first

**1. `ast/build.blood:309-323`: the heart of `many` is the hardest code in the folder.**
- `x, y, z` stand for three unrelated counters. Each `if` and `while` also has a statement squeezed in after its `{`.
- I would use names and one statement per line:
```
let before_end = before.len.to_u64()
let open_end = b.open.len()
let after_end = after.len.to_u64()
if len > 0 {
    // The last child needs no link.
    let last = if after_end > 0 {
        after_end -= 1
        after.raws[after_end]
    } else if open_end > start { ..
```
- Measured: no slower (parsing +0.4 to 0.5%, noise).
- Don't merge it into one loop over "child i from the end". That reads even better, but parsing got 4 to 6% slower.

**2. `ast/item.blood:514, 546, 551, 556, 562, 569, 574`: `and(and(and(and(FEW, type_params), of_trait), ..), predicates)`** has to be read from the inside out.
- `and` sounds like logic, and `FEW` is really "none".
- Write a method instead: `NO_CHILDREN.plus(type_params).plus(of_trait).plus(Option<Id<Type>>.Some(ty)).plus(predicates)`.
- It has to be `pub fn Few.plus`, because a `priv` method is only visible in its own file.
- Measured: compiles, passes, and is part of the variant in finding 1 that costs nothing.

**3. Bit layouts are spread over four files, with raw shifts.**
- The flags of a first word are in `build.blood:246` (`HALF`), `expr.blood:387` (`REF_MUT`, which `type.blood` also uses), `expr.blood:464-465` (closures) and `item.blood:139-148`.
- `head >> 8` is written out in `expr.blood:286`, `item.blood:441` and `span.blood:34, 55, 71, 78`.
- Put all layouts in one table in `kind.blood`, and add `token_of(node)` next to `kind_of`. Then only `tree.blood` and `push` know how `Row` is packed.

**4. `ast/item.blood:143-145`: two flags mean different things per kind.**
- `HAS_TYPE` is a result, a type or a trait. `HAS_MORE` is bounds or a value.
- All 8 low bits are used, so the sharing is needed. The names can still be honest: `HAS_BOUNDS = 128`, `HAS_VALUE = 128`, `HAS_RESULT = 64`, `HAS_TRAIT = 64`, with a comment that they share a bit.

**5. The same few words mean different things.**

| Word | Meanings | I would write |
|---|---|---|
| `first` | A token number (`build.blood:161`), the flags word (`item.blood:271`), the first child (`expr.blood:147`) | `first_token`, `flags`, `first_child` |
| `at` | `at(first)` packs a token into a word (`build.blood:232`), `tree.at` reads a list, `node_at` reads a node | `starts_at(token)` for the first |
| `part` | A free function that cuts a list (`tree.blood:113`), `Parts.part`, which takes the next child (`item.blood:169`), and the struct `Parts` | `sublist`, `Parts.take`, `Parts.take_list`, `Parts.take_rest` |
| `open` | The stack (`build.blood:47`), the method that opens a list (`:97`), and a bracket token in many builders | `pending` for the stack |

**6. Children in `extra` are read by reversed number.**
- `expr.blood:208`: `.IfElse` reads `extra 1` as the condition and `extra 0` as the block. That only makes sense next to `[then.raw, condition.raw]` in `expr.blood:432`.
- The same happens in `expr.blood:159, 211, 269`, `item.blood:219-235` and `path.blood:50`.
- Add one helper that counts in source order, `link(tree, node, shape, i)`, as `nth_child` already does (`tree.blood:164`). I didn't time this.

#### Smaller

**7. `children(tree, raw, node, 1)`: a bare number that repeats `Shape.words`**, at about 30 places (`expr.blood:157-254`, `item.blood:194-406`, `pat.blood`, `type.blood`, `path.blood`).
- Reading it from the table removes the parameter, but measured `read` got 2.5 to 6.5% slower.
- I would keep the argument, and say at `tree.blood:104` that it must equal `Shape.words`.

**8. `Id<Type> { raw: .. }` is written out about 200 times.**
- `expr.blood:294` has a helper, but only for `Expr`, and only the second half of the file uses it.
- A generic `priv fn id<T>(raw: u32) -> Id<T>` gives `id(one(mut b, .TypeList, close, at(open), item.raw))`.
- Measured: types are inferred and the tests pass in `type`, `path` and `pat.blood`. I didn't time it.

**9. Lists are typed as something they aren't.**
- `pat.blood:54` reads `children<PatField>` and then uses item 0 as a `Path`. So do `expr.blood:163, 167, 214`, `item.blood:373, 387` and `path.blood:46`.
- Use `children<Node>` and let `part` give the real type, as its second type parameter already allows.

**10. Two comments are wrong or incomplete.**
- `kind.blood:4` says "Kinds of the same class are next to each other". They aren't: `ArgEquals` and `ArgBounds` follow the paths, and `HoleDebug`, `FieldInit`, `Arm` and `Block` are among the expressions. Only the order of the operators matters, because `op_after` and `kind_after` (`expr.blood:246-250`) calculate with it. Say that instead.
- `tree.blood:82` says what a node's main token is, but leaves out that `match` and blocks have their closing brace. At `expr.blood:452`, `token` is the `match` and isn't the main token. An error that points at `tree.token(id)` would land on the `}`.

**11. Rules about storage are repeated without a name.**
- `shape.children == 2 && shape.words == 0` is in `tree.blood:166` and `:198`. `shape.children + shape.words > 2` in `span.blood:87` means "is in `extra`".
- Where words or links start is worked out separately in `tree.blood:167, 199` and `span.blood:59`.
- Add `Shape.is_pair`, `Shape.in_extra`, and `last_word` next to `first_word`.

**12. `item.blood:278`** adds three `if .. { 1 } else { 0 }` in one line to count what comes after the parameters. Write `parts.count(HAS_TYPE) + parts.count(HAS_WHERE) + ..`.

**13. Fallbacks don't say what they expect.**
- `Expr`, `Pat`, `Type`, `Stmt` and `Path` check in `_ =>` that the class fits.
- `TypeArg` (`path.blood:66`), `Param`, `UseTree`, `Meta` and `Field` (`item.blood:354, 392, 408, 332`) don't, so a wrong id shows up later and elsewhere. Add the same `assert`.

**14. Long lines.**
- 109 lines in the eight source files are over 120 characters, 46 of them in `item.blood`. The longest is 210 (`item.blood:560`).
- Break signatures with more than about five parameters. `SHAPES` rows are fine as they are.

**15. `random_tests.blood`** (1,714 lines)
- Cases are picked by number, such as `10 =>` or `38 =>` up to 45, without saying which syntax that is. A short comment on each arm would do.
- `Want.words` holds values in an order that only the matching `see_*` function knows (`:5`).
- `place` gives `99` for "not found" (`:395`); an `assert` is clearer.

**Good as it is:** the file comments in `tree.blood` and `build.blood`, the syntax comment on every variant, `Shape` as the one table for walking and spans, the separate `Id<T>` types, and the trap tests.

### Structs and enums

Sizes, alignment and struct field positions are measured with `size_of`, `align_of` and `offset_of`. Padding inside enums is reasoned from the sizes. Blood reorders struct fields, largest alignment first. An enum's tag is never put in the payload's padding: an enum of a `u8` and a `u32` takes 12 bytes.

#### Stored for every node

| Type | Bytes | Fields | Padding | Packed |
|---|---|---|---|---|
| `Row` | 8 | `head` 4 (kind 8 bits, token 24 bits), `data` 4 | 0 | **Yes**, bit fields, and `data` changes meaning per kind |
| `extra` entry | 4 | A count, a word or a child | 0 | **Yes**, first words hold a token and flags |
| `Kind` | 1 | 172 values | 0 | No, but it carries facts such as `Call1`, `LetTypeElse` and `PatBindMut` |

#### Once per file, or a few

| Type | Bytes | Fields | Padding | Packed |
|---|---|---|---|---|
| `Tree` | 48 | Two `Vec`s | 0 | Nodes and `extra` are split |
| `Builder` | 80 | `tree` 48, `open` 24, `innermost` 4 | 4 | No |
| `Walk` | 40 | `left` 24, `tree` 8, `before` 8 | 0 | No |
| `Shape` | 7, in a table of 256 (1,792 bytes) | Seven 1-byte fields | 0 | No |

#### Handles and values on the stack

| Type | Bytes | Fields | Padding | Packed |
|---|---|---|---|---|
| `Id<T>`, `Pending<T>` | 4 | One `u32` | 0 | A number in place of a pointer |
| `List<T>` | 16 | `last` 8 (`Option<u32>`), `len` 4, `end` 4 | 3 in the `Option` (the tag needs 1 byte) | Numbers in place of values |
| `Items<T>` | 32 | `tree` 8, `list` 16, `next` 4 | 4 | No |
| `All` | 8 | `next`, `len` | 0 | No |
| `Mark` | 16 | Four `u32` | 0 | `u32` in place of `u64` |
| `Few` | 20 | `raws` 16, `len` 4 | 0 | No |
| `Parts` | 24 | `all` 16, `flags` 4, `next` 4 | 0 | `flags` is a first word |
| `Span` | 16 | `first`, `last`, `skip`, `take` | 0 | No |
| `Head` | 16 | `first`, `token`, `name` 4 each, `vis` 1 | 3 | No |
| `Body` | 8 | Tag and 4 | 3 | No |
| `TypeParams`, `Where`, `Bounds`, `TooManyTokens` | 0 | None | 0 | No |
| `Class`, `First`, `Last`, `Start`, `Vis`, `Receiver`, `FieldsKind`, `UnaryOp`, `BinaryOp` | 1 | A tag | 0 | Not in themselves. `Vis`, `Receiver` and `Start` become bits when stored |

#### What `get` gives (never stored)

None of these are packed. Every enum with data has 3 bytes of padding after its tag.

| Type | Bytes | Largest variant, or the fields | More padding |
|---|---|---|---|
| `Node`, `Attribute` | 8 | One id | |
| `Path` | 24 | `Generic` 20 | |
| `TypeArg` | 24 | `Bounds` 20 | |
| `Type` | 28 | `Fn` 24 | |
| `Pat` | 28 | `Struct` 21 | 3 after `has_rest` |
| `Expr` | 44 | `MethodCall` 40 | |
| `Stmt` | 36 | `Let` 29 | 3 after `vis` |
| `Item` | 76 | `Fn` 69 | 3 after `vis` |
| `Fields` | 20 | A list, 16 | |
| `Param` | 12 | `Typed` 8 | |
| `UseTree` | 28 | `Group` 24 | |
| `Meta` | 24 | `List` 20 | |
| `StructRest` | 8 | `Base` 4 | |
| `Format` | 12 | `Other` 8 | |
| `File` | 16 | `stmts` | |
| `Block` | 24 | `stmts` 16, `value` 8 | |
| `Arm` | 16 | `guard` 8, `pat` 4, `body` 4 | |
| `FieldInit`, `PatField` | 8 | Two of 4 | |
| `Hole` | 16 | `format` 12, `value` 4 | |
| `Field` | 16 | `name` 8, `ty` 4, `vis` 1 | 3 |
| `Variant` | 24 | `fields` 20, `name` 4 | |
| `TypeParam` | 28 | `bounds` 16, `default` 8, `name` 4 | |
| `Predicate` | 20 | `bounds` 16, `ty` 4 | |

**Only in tests:** `Want` 72 (3 padding), `Gen` 120 (4 padding), `Source` 296 (none). Not packed.

### The packed ones: for and against

Variants I built, compared with the code as it is (`common.roze` / `varied.roze`, all measured):

| Variant | Tree memory | Parsing | Walk | Read every node |
|---|---|---|---|---|
| **Now:** 8-byte `Row` | 3.58 / 5.73 MB | 4.5 / 12.0 ms | 0.59 / 3.5 ms | 2.9 / 6.4 ms |
| `Row { kind, token, data }`, 12 bytes | **+38% / +35%** | 0% / +1% | +9 to 13% / +4 to 5% | **-11 to -13% / -2 to -5%** |
| Three arrays, 9 bytes | +9% / +9% | +6 to 8% / +5 to 6% | 0 to -3% / -2 to -3% | -4 to -6% / -5 to -7% |
| `List` of 12 bytes, `last` a plain `u32` | 0 | 0% | 0 / -3 to -4% | +3 to 4% / 0 to -2% |

**1. Kind and token in one `u32` (`Row.head`): keep.**
- For: unpacked, 3 of the 12 bytes would be padding. It saves 1.35 and 2.0 MB, and 20 to 24% of everything held after parsing. Building costs nothing extra.
- Against: shifts in the code, a limit of 2^24 tokens per file and 256 kinds, and slower reading. If passes over the tree become the slow part, this is the first thing to try again.
- Three arrays are the middle way: 9% more memory for faster reading and plain fields, but slower parsing and three `Vec`s to keep in step.
- The limit is checked by `Builder.new` and on every token, so it can't go wrong silently. Do finding 3, and the shifts are out of sight.

**2. `data` is a name, a child, a token with flags, or a place in `extra`: keep.**
- For: 75 to 79% of nodes need nothing in `extra`.
- Against: only the kind says what the number means, so reader, builder and `Shape` must agree. The random test that compares `extra` with the table guards this well.
- It is unused in 14 to 21% of nodes. Rows of different lengths would save 14 to 15% (calculated), close to the 16% in `tree.blood:7`. The reasons given there against it are right.
- `tree.blood:9` says separate arrays with two numbers take 50% more. I calculate 37 to 40%. Measure it again or drop the number.

**3. No link to the last child: keep.**
- For: an explicit link would add 0.88 and 1.52 MB, 25 to 27% of the bytes used (calculated from every node of both files). Node order also gives `Tree.all` and tables by node for free.
- Against: `raw - 1` is all over the code, and the parser has to build in order. The `is_last` check traps if it doesn't.

**4. Token and flags in the first word: keep the bits, name them.**
- For: a word of their own for the flags would add 107 and 215 KB, about 3 to 4% (calculated).
- Against: this is the smallest saving and the hardest to read (findings 3 and 4). It is the one I would give up first if the names don't help.

**5. Facts in the kind: keep.**
- For: `Call1` alone saves 219 KB (6%) on `common.roze`, but 81 KB (1.4%) on `varied.roze` (calculated). The `Let*`, `PatBind*` and `Break*` kinds save a flags word each.
- Against: 172 kinds, and `let` has seven of them.

**6. `Id`, `List` and `Pending` as numbers: keep.**
- For: half of a pointer, `Copy`, and no ownership problems. The type parameter stops mix-ups of kinds.
- Against: nothing stops using an id with the wrong tree, or after `rewind`. Both are documented.
- `List` could be 12 bytes, which makes `Expr` 36 and `Item` 64. Nothing stores a `List`, and it wasn't faster beyond noise, so the clearer `Option` should stay.

**7. `Mark` with `u32`: keep.** Everything it counts fits in 32 bits, and it costs no readability.

**Right not to pack:** `Shape` (1.8 KB once, and packing would add shifts to every step of a walk), `Span`, and everything that `get` gives. Those live on the stack for a moment, so their padding costs no heap.

### Order I would do it in
1. Findings 1 and 2. Both are measured as free.
2. Findings 3 and 4, which make the packing bearable.
3. Findings 5, 6 and 10.
4. The rest when those files are touched anyway.

The variants and raw timings are in `<scratch>/review_ast`: `row12`, `soa`, `list12`, `named` (findings 1 and 2), `many`, `tablewords`, `idfn`, and `runs.txt`, `runs2.txt`, `runs3.txt`.

## Review of `parser/` (branch claude/compassionate-edison-74jo2y, b540683): readability and struct packing

**In short**
- The file split, the header of `parse.blood`, the error names and the tests are good.
- Three things make it hard to read: `skip()`, predicates that change state, and names with two meanings.
- Blood reorders fields by itself and refuses `@repr(packed)`, so no struct is byte-packed.
- Four things are packed by hand. I would unpack one of them, the `flags: u32` of expressions. That costs nothing measurable.

Nothing in the repository was changed. Scratch files are in `<scratch>/review_parser`. **[M]** is measured, **[R]** is reasoned.

### 1. Readability

#### Most important

**1. `parse.blood:338-413`, `skip`.** It has 76 lines, one loop, six ways out and four kinds of decisions.
- `depth` (346) is the number of open brackets before `leave_brackets` may drop some. `n` (385) is the number after that. The pair is only explained by `if n == 0 && depth > 0`.
- Line 388 puts three branches on one line of 159 characters.
- I would split it into three functions, so that the loop reads as "found, blocked, next statement, bracket, step":
  - `is_stop(stop, kind)`: the match at 348-355
  - `cannot_cross(p, stop, kind)`: 357-362
  - `close_bracket(mut inside, kind)`: 384-388

**2. `parse.blood:221`, `is_known(mut p)`.** It sounds like a question, but it overwrites `p.failed`, so asking twice gives another answer.
- `if !is_known(mut p) { report(..) }` is written out 9 times: `parse.blood:172, 282, 445, 454, 485, 501`, `stmt.blood:75, 96`, `expr.blood:819`.
- I would add `report_new(mut p, first, last, code)` and call the function `note_failure`. I tried the helper, and the tests pass [M].

**3. "skip" has two meanings.**
- `skip(..)`, `skip_group` and `lost` are about recovery.
- `p.skipped` (`parse.blood:68`), `wrong_skip` (`stmt.blood:104`) and `SkipPlace` are about a `_` or `..` as a value.
- `stmt.blood:23-24` has both, one line after the other. I would write `p.placeholder`, `report_placeholder` and `PlaceholderPlace`.

**4. `p.kind` has three meanings (`parse.blood:52`), and `is_half` (145) hides that.**
- It is the next token, the rest of a split token, or `Eof` while lost.
- While lost, `is_half` is `Half` for any token but `Eof`. So callers need guards: `if p.lost {..}` at 126, `!p.lost &&` at 289, and the order of the lines in `get_lost` (215-217).
- `is_half` also sounds like a bool, but gives an `ast.Start`, hence `is_half(p) == .Half` at 126, 215 and 289.
- I would write `start_of(p) -> ast.Start` and `is_split(p) -> bool`, with the `lost` check inside.
- Add `kind_at(p, token)` too. `p.kinds[x.to_u64()]` is there 29 times.

**5. "bound" has two meanings.**
- `starts_bound` and `bound_value` (`pat.blood:234, 239`) are the end of a range.
- `starts_bound_path`, `bound` and `bounds` (`type.blood:450-464`) are traits.
- I would rename the first two to `starts_range_end` and `range_end`.

**6. The header says things that don't hold (`parse.blood:1-2`).**
- "It never goes back to a token": `expr.blood:163` does `p.at = token`. That is one token, right before giving up, so still linear.
- "a second or third" token of lookahead: `receiver` (`item.blood:193-200`) looks up to four past the next one, for `&'a mut self ::`.
- I would say "goes back at most one token, only to report it", and name `receiver` as the exception.

#### Repetition

**7. `let _ = bump(mut p)` is there 91 times.** `if p.kind == X { let _ = bump(mut p) }` and `eat` are also mixed, for example `expr.blood:753` and `764`. I would add `advance(mut p)`, and use `eat` wherever the next token decides.

**8. The same comma list of expressions is at `expr.blood:306`, `618` and `643`.** Patterns already have `pats` for this, so I would add `exprs(mut p, items, open, bracket, depth)`. I tried it, and the tests pass [M].

**9. Six lines for the attributes of a field are at `item.blood:232-237`, `254-259` and `291-296`.** The mark is called `list` there, next to a real list. I would make one helper that gives `Option<ast.Pending<ast.Attribute>>`, and call the mark `mark`, as elsewhere.

**10. Smaller repeats**
- Whether a value follows: `expr.blood:185`, `208` and `435`. → `has_value(p, flags)`
- A name or `_`: `item.blood:430` and `475`. → `name_or_underscore`
- Saving `p.deepest` in `around`: `expr.blood:116/126` and `377/387`, and `type.blood:29/50/86`, where the early return needs a copy of its own. At least use one comment and one pair of helpers.

#### Smaller

**11. `expr.blood:113, 142`: `min`, `flags`, `depth`, `first` and tokens are all `u32`.** `binary(mut p, 0, LINE, depth + 1)` and `expr(mut p, 0, depth + 1)` don't say what the `0` is, and swapped arguments compile. See `flags` in section 2.

**12. `expr.blood:29-48`: strengths 1 to 5 have names, 6 to 12 are bare numbers.** Name all or none. `power` and `operator` are also two tables over the same kinds that have to agree.

**13. `stmt.blood:4-5`: `scope: Stop` "is `Block` or `File`", but the type also allows `Brace`, `List(..)` and others.** I would make a `Scope { Block, File }` of its own.

**14. Conditions that do work**
- `stmt.blood:50` reports an error as the fourth part of an `||`.
- `type.blood:425` starts with an empty branch, `if p.lost {} else if ..`, and is 179 characters long.
- `type.blood:442` parses inside an `&&`.
- I would use early returns and one statement per effect.

**15. Long lines.** 28 lines outside the tests are over 140 characters. The worst are `type.blood:425`, `parse.blood:250` and `329`, `item.blood:380`, `expr.blood:602` and `item.blood:345`. At 345, `has_params` deserves a function of its own, with the cases in its comment.

**16. Locals hide the function that made them.** Examples are `let pat = pat(..)`, `let path = path(..)`, `let label = label(..)`, `let attributes = attributes(..)`, the parameter `last` of `report` next to `last(p)`, and the parameter `close` of `more`. It is legal, but it makes searching harder. I would only fix `last` and `close`.

**17. `enter` (`parse.blood:509`) gives a bool that 10 of 14 callers drop.** Say in its comment when dropping it is fine: when the function sees `Eof` and ends by itself.

**18. `item.blood:508-509` and `parse.blood:70`: pairs `(u32, u32)`.** One pair is first and last token, the other is token and statement. I would use small named structs.

**19. `item.blood:528-545`: `is_test` is saved, cleared and merged again in the loop.** A `meta` that returns what it found would be clearer.

**20. `parse.blood:90-105`, `parse`**
- Line 93 is a search written as a loop with an `if`. Use a named helper `unclosed_at`.
- `names.take()` needs a comment: the parser owns the table meanwhile, and puts it back at 102.

**21. Tests**
- The token numbers in the tables of `error_tests.blood` are counted by hand, which is hard to check. Marks in the source, such as `let a = «;»`, would show the place.
- `NESTED` (`robust_tests.blood:209`) is a 4-tuple, read as `.0`, `.1` and `.3`. Use a struct.
- `is_sound` and `sound` differ only in what they take.
- `robust_tests.blood:58` repeats the condition that is `is_valid` at 55.
- `bench/parser.blood:42, 74` ties `times[0..4]` to names by position.

I built items 2, 7 and 8 together (variant `help`): all 41 parser tests pass, with 0.2% more instructions [M].

### 2. Sizes and packing

Sizes, offsets and alignment come from `size_of`, `offset_of` and `align_of` [M]. Padding is worked out from them [R], assuming a 1-byte tag in an `Option`.

| Type | Size | Fields (bytes) | Padding | Packed? |
|---|---|---|---|---|
| `Parser` | 296 | `b` 80, `names` 72, `errors` 24, `src` 16, `kinds` 16, `tokens` 8 (a view), `own_types` 8, `failed` 12, `unclosed`, `lifetime_stmt` and `skipped` 8 each, `at`, `page`, `deepest`, `stmt` and `missing_braces` 4 each, `kind` 1, eight bools 1 each | 7 at the end, 12 in the four `Option`s | Only `own_types`, and the meaning of `kind` |
| `Parsed` | 72 | `tree` 48, `errors` 24 | 0 | No |
| `Error` | 12 | `first` 4, `last` 4, `code` 1 | 3 | No |
| `Error.Code` | 1 | no payload | 0 | No |
| `Named` | 8 | `token` 4, `name` 4 | 0 | No |
| `Attributes` | 44 | `doc` and `other` 12 each, `derive` and `copy` 8 each, `has_clone` and `is_test` 1 each | 2 at the end, 12 in the `Option`s | No |
| `Stop` | 2 | tag, `lexer.Kind` | 0 | No |
| `Operator` | 2 | tag, `ast.BinaryOp` | 0 | No |
| `PathIn`, `Place` | 1 each | no payload | 0 | No |
| `Source` (tests) | 288 | `tokens` 120, `names` 72, `parsed` 72, `src` 24 | 0 | No |
| `Shape` (tests) | 40 | `src` 16, three views of 8 | 0 | No |

#### What is packed

**a. `own_types: u64`, one bit for each `names.Word` (`parse.blood:85`, `type.blood:204`)**
- For: "none" is `0`, "all" is `u64.MAX`, a check is one `&`, and it is easy to take out of the parser at the end.
- Against:
  - It holds at most 64 words. There are 41 now, and nothing at the definition of `Word` says so.
  - "All" is a special value that only a comment explains.
- Measured: with `[bool; 41]` and a bool, instructions are the same (+0.01%) and the tests pass [M]. So speed is no argument, and the memory is about 40 bytes once [R].
- **Verdict: keep it, because the code is shorter.** Add a check that `WORDS <= 64` and a name for `u64.MAX`.

**b. `flags: u32` with `NO_STRUCT`, `LINE` and `ALLOW_LET` (`expr.blood:7-11`)**
- For: one register, and a mask drops several rules at once. rustc's `Restrictions` is the same idea.
- Against:
  - It is the same type as `min`, `depth` and tokens.
  - `flags & X != 0` is a double negative for `NO_STRUCT`.
  - It saves no memory, as it is only ever an argument.
- Measured: a struct of three bools passes all tests, with +0.08% instructions and the same time within noise [M].
- **Verdict: unpack it.** Use `Rules { no_struct, is_line, allows_let }`, with constants for the usual ones.

**c. `kind` also holds "lost" and "half a token" (`parse.blood:52`)**
- For: every loop and `match` ends by itself at `Eof`, without a check for `lost` on the hot path.
- Against: finding 4. `lost` and `lost_in_token` have to be kept next to it anyway.
- **Verdict: keep it**, but only behind the two helpers of finding 4.

**d. `page` with the lexer's split offsets (`lows: u16` and `pages`)**
- For: 2 bytes less for each token, so 1.8 MB less for the 919,621 tokens of `varied.roze` [R].
- Against: `word` only works for tokens in order, as `page` never goes back. Everything else has to use the slower `tokens.start`.
- The step back at `expr.blood:163` is safe, because no name is read in between [R].
- **Verdict: keep it.** Put the "in order only" rule at `word` (147), not just "For `Tokens.next_start`".

#### What isn't packed, and whether it should be

**`Parser`: no.**
- There is one for each file.
- Bits for the bools and special values for the `Option`s would give 272 bytes instead of 296 [R], so 24 bytes in total.
- It would cost masks on `lost` and `has_let`, and special values that can be forgotten.

**`Error`: no, but it is the only real candidate.**
- For: tokens are below 2^24, so `first` and `code` fit in one `u32` and `last` in another. That is 8 bytes instead of 12.
- Against: it is public, it would need functions in place of fields, and correct code has none.
- The worst source I tried, `a.0;` repeated to 400 KB, has 100,000 errors [M]. That is 1.2 MB, or 0.8 MB packed [R].

**`Attributes`: no.** It only lives on the stack. Special values for the `Option`s would save 16 bytes [R].

**The small enums: no.** They have no padding.

### 3. Measurements

Variants against the original. Time is the fastest `parsing` of 4 runs, and instructions are for one whole run of lexing and parsing `varied.roze`.

| Variant | `common.roze` | `varied.roze` | Instructions |
|---|---|---|---|
| Original | 4.77 ms | 13.00 ms | 202.69 M |
| `flags` as a struct | 4.75 ms | 12.96 ms | 202.84 M |
| `own_types` as bools | 4.73 ms | 12.84 ms | 202.70 M |
| Helpers of findings 2, 7 and 8 | 4.72 ms | 12.71 ms | 203.14 M |

The time differences are noise: the instructions differ by at most 0.25%.

**Heap of `varied.roze` [M]:** tree 5.73 MB, tokens 2.95 MB, names 1.31 MB. The parser's own structs don't show up in that. What counts is the tree and the tokens, which were reviewed already.

**Stack [M]:** "less than 1 MB" (`parse.blood:26`) holds. All 158 `NESTED` forms at depth 500 run with 384 KB in release, where 5 of them crash with 256 KB, and with 512 KB in debug.

### 4. What I would do first
1. Split `skip`.
2. Add `report_new`, and rename `is_known`, `p.skipped` and `starts_bound`.
3. Make `flags` a struct.
4. Put `is_half` and the raw `kinds[..]` reads behind helpers.
5. Correct the header, and add the check that `WORDS <= 64`.

**Not done:** I didn't build a packed `Error` or a smaller `Parser`, and I didn't try the split of `skip`.
