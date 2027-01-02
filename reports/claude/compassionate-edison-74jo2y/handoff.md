# Handoff: what missed the 10x target

## Phase 1: Lexer

**Result:** 10x is reached in memory, also with the ids of names added. In time it is reached for `lexer.lex`
alone, and **not** when both sides do the same work (7.3x and 5.7x), nor against `rustc_lexer` alone (3.1x).

### The reference was too slow
rustc's `stream` also timed `SourceFile::new`, which hashes the source with MD5 and finds its lines. rozec does
neither, so `bench/rustc_ref` now does it before the clock starts. That took `stream` on `common.roze` from
about 51 to 40 ms and from 27.98 to 26.93 MB, and `parse` from about 113 to 100 ms and from 76.3 to 75.3 MB.
Older ratios (13.4x, 9.2x) are replaced by the ones here.

### Measurements
Minimum of 3 runs of 200 (rozec) or 15 (rustc) iterations, interleaved on the same machine. Medians are 4 to 15%
higher on both sides. `rust.rs` is 12 MB of rustc's source, which doesn't repeat itself like `common.roze` does.

| | rustc | Before the review | Now | Now, against rustc |
|---|---|---|---|---|
| `common.roze`, tokens only | 39.47 ms | 3.30 ms | 3.24 ms | 12.2x |
| `common.roze`, and names and brackets | 39.47 ms | not measured | 5.40 ms | **7.3x** |
| `common.roze`, against `rustc_lexer` | 10.12 ms | 3.30 ms | 3.24 ms | **3.1x** |
| `rust.rs`, tokens only | 159.7 ms | 13.3 ms | 12.9 ms | 12.4x |
| `rust.rs`, and names and brackets | 159.7 ms | not measured | 28.0 ms | **5.7x** |
| `rust.rs`, against `rustc_lexer` | 43.3 ms | 13.3 ms | 12.9 ms | **3.4x** |
| Heap of `common.roze`, tokens only | 26.93 MB | 3.06 MB | 1.94 MB | 13.9x |
| Heap of `common.roze`, and ids | 26.93 MB | not measured | 2.55 MB | 10.6x |
| Heap of `rust.rs`, tokens only | 92.24 MB | 9.29 MB | 5.63 MB | 16.4x |
| Heap of `rust.rs`, and ids | 92.24 MB | not measured | 7.72 MB | 11.9x |

rustc's side also keeps ends, bracket trees and ids of literals. rozec's also keeps comments and checks UTF-8.
The heap with ids leaves out the table of different names, about 60 KB for the 1,991 in `common.roze`.

### Improvements
- **Starts in 16 bits.** A token takes 3 bytes, not 5. The high bits come from `pages`, one entry for each
  64 KB of source, so most files have none. Reading in order costs one predictable comparison
  (`Tokens.next_start`), reading anywhere a binary search over the pages (`Tokens.start`).
- **Names** are in their own namespace, `names/`, for the parser to call on each `Ident`. The id then goes
  straight into the tree, and isn't stored twice. About 8 ns per name on `common.roze`.
- **Spare memory** is given back when a source starts dense and goes on thin. Before, 2 KB of `;` in front of
  comments could hold 5 bytes for each byte of the source.

### Tried without success
| What | Result |
|---|---|
| Collect 1,024 tokens, then find their kinds in one loop without branches (two versions) | 5 to 17% slower |
| Write tokens 2 or 4 at a time to save mispredicted loop ends | Within noise, 0 to 5% slower |
| Not storing comments, but finding them again between tokens | 0.26 MB less, but finding all took 20 ms. Put back |
| Names with their text in the hash table (24 bytes a slot, not 8) | 3 to 5% faster, 3 times the table. Not kept |
| Hash table at most a quarter full | No difference |
| `--opt 3`, `--lto full` | No difference |
| `--pgo` | Didn't link here, so unknown. rustc ships with PGO |

### Why not 10x
- **Like for like** would need 3.95 ms. The lexer takes 3.24, names about 1.2 and brackets and finding the names
  about 0.9 ms. rustc's interner does as little as ours: the gain is all in the lexing.
- **`rustc_lexer`** stores nothing and finds no keywords. 10x would be 1.0 ms, or 1.9 ns for each token
  including its kind and start. The loop over the tokens of a block alone takes about 2 ms.
- Names cost more in `rust.rs` (30,000 different ones, and a source that has left the cache by then). In files
  of 200 KB, names and brackets included, it is 10.2x (`common.roze` cut off) and 5.7x (`parser/expr.rs`).

### Left to try
1. Add names while lexing, where the text is in a register already. Saves reading it again, but ties the lexer to
   a table that all files share, which stands in the way of lexing files in parallel.
2. AVX-512 (`vpcompressb`) for starts. Blood builds for AVX2 by default.
3. PGO, once the profile runtime links.

## Phase 2: AST

**Result:** 10x is reached in memory (13.3x). In time it is reached only for a walk over `common.roze` that doesn't look at the
nodes. **A pass that reads every node is 3.4x faster there, and 1.9x in code that doesn't repeat itself.**

### The synthetic benchmark
Its size was right and its walk too slow. To check, `ast::Crate` was written out node by node and loaded into a rozec `Tree`, with the
same kinds, words and children (a scratch tool, not in the repo; the parser makes it unnecessary). `common.roze` has 325,945
nodes, against 331,000 in the synthetic tree, and the same heap. But `common.roze` repeats 4,000 nodes 81 times, which a branch
predictor learns, on both sides. So a second tree was measured: 2 MB of rustc's source, 91 different files. Syntax that Rozette doesn't
have became the nearest node there or was left out, so it has 141,107 nodes for rustc's 200,474, and its ratio is an estimate.

### Measurements
Minimum of 3 interleaved runs of 200 (rozec) or 15 (rustc) iterations. Medians are 4 to 30% higher.

| | rustc | Before the review | Now | Now, against rustc |
|---|---|---|---|---|
| Heap of `common.roze` | 48.34 MB | 3.63 MB | 3.63 MB, of which 3.49 used | **13.3x** |
| Walk, `common.roze` | 12.2 ms | 1.28 ms | 0.98 ms | **12.4x** |
| Walk, rustc's source | 4.70 ms | 1.55 ms | 1.36 ms | **3.5x** |
| Walk and read each node, `common.roze` | 12.2 ms | 4.06 ms | 3.59 ms | **3.4x** |
| Walk and read each node, rustc's source | 4.70 ms | 2.65 ms | 2.50 ms | **1.9x** |
| Walk, synthetic tree | 12.2 ms | 2.67 ms | 2.68 ms | 4.6x |
| All nodes, children first, `common.roze` | | 0.19 ms | 0.19 ms | |
| Build, synthetic tree | | 4.54 ms | 4.59 ms | |

rustc's visitor matches on each node to find its children, so reading is the like for like comparison. It gets references to
what is there already, and rozec makes a new enum of up to 44 bytes.

### Improvements
- **Walk:** children are added in one loop, and `next` is always inlined. Without that, only the first loop in a program gets it, and
  every other one took half as long again.
- **Lists are checked.** Using any but the innermost open list traps, for 1% of the build time.
- **9 fewer kinds** and 2 new ones, as flags moved into numbers that were unused. No change in size.

### Tried without success
| What | Result |
|---|---|
| The next node in a field and not on the stack | About 20% slower on `common.roze`, 4% faster on rustc's source |
| Walk without branches for up to two children | 3 times slower on `common.roze`, 25% on rustc's source: each node then waits for the one before |
| Always inlining `Tree.get` for `Expr` | 8 to 10% faster on `common.roze`, 2% on rustc's source. Not kept, as every use would hold the whole function |

### Why not 10x
- Both sides have to branch on what each node is. In code that doesn't repeat itself, a wrong guess by the processor costs about as
  much as all other work on a node here.
- rustc's tree is fresh from the parser, so its nodes are still next to each other.
- Source order needs a stack in this layout. `Tree.all` doesn't, and takes 0.6 ns for each node.

### Left to try
1. Passes that don't need source order should use `Tree.all`.
2. Measure again with the parser's own trees, which replaces the synthetic benchmark.

## Phase 3: Parser

**Result:** 10x is reached for the memory of the tree (13.5x and 12.5x), and in time on `common.roze` (10.4x). **In time on `varied.roze`, which is closer to
real code, it isn't: 8.5x.** Neither is it for all memory held on that file (7.9x), nor for reading the tree (3.3x and 2.1x).

### Measurements
Minimum of 3 interleaved runs of 200 (rozec) or 15 (rustc) iterations, and below it the median of the 3 medians. Source to tree, with lexing and names.

| | rustc | Before the review | Now | Now, against rustc |
|---|---|---|---|---|
| `common.roze`, time | 93.3 ms | 9.50 ms | 9.00 ms | **10.4x** |
| median | 99.0 ms | 10.60 ms | 9.99 ms | 9.9x |
| `varied.roze`, time | 179.2 ms | 22.3 ms | 21.0 ms | **8.5x** |
| median | 187.4 ms | 24.9 ms | 22.8 ms | 8.2x |
| First 200 KB of `varied.roze`, time | 5.12 ms | 0.83 ms | 0.76 ms | **6.7x** |
| `common.roze`, tree | 48.34 MB | 3.63 MB | 3.58 MB | **13.5x** |
| `varied.roze`, tree | 71.76 MB | 5.62 MB | 5.73 MB | **12.5x** |
| `common.roze`, everything held | 75.28 MB | 5.65 MB | 5.58 MB | 13.5x |
| `varied.roze`, everything held | 79.22 MB | 9.75 MB | 9.99 MB | **7.9x** |
| Read every node, `common.roze` | 11.9 ms | 3.97 ms | 3.60 ms | **3.3x** |
| Read every node, `varied.roze` | 16.6 ms | 8.37 ms | 7.84 ms | **2.1x** |
| Walk only, `varied.roze` | 16.6 ms | 4.14 ms | 4.42 ms | 3.7x |

- The machine was faster than on the day before, for both sides. Ratios from different days can't be mixed.
- "Everything held" counts rozec's tokens (2.95 MB on `varied.roze`), as spans need them. rustc has its spans in the tree, and its tokens are gone by
  then. Before its parser is dropped, rustc holds 122 MB.
- Small files have a lower ratio, and most real files are small. Branches that repeat in a big file are guessed right more often.

### Improvements
- **Names:** the text of a name up to 15 bytes is in one row of 16 bytes, so finding it reads one place and not three, and the table has 4 bytes for each slot
  and not 8, which pays for more empty ones. The end of longer names is no longer hashed byte by byte. This is most of the gain, which is 5 to 9% in all.
- **Room for `extra`** was guessed a hair too small for `varied.roze`, which cost two copies of 1.6 MB.
- **Lists:** `ast.many` is inlined, as its loops have a fixed length for most nodes. 1 to 2%.

### Tried without success
Measured against the version before each, on 200 KB (40 runs) and 3.6 to 6.4 MB (4 to 8 runs).

| What | Result |
|---|---|
| Ids for 64 tokens at a time in a loop of their own | 8 to 12% slower. Before, names are looked up while the parser already goes on |
| Finding the end of a name with two table lookups, as the lexer does | No difference |
| The hash in each slot again, to skip comparing | No difference, twice the table |
| A table that is half full, not a quarter | 5% slower on 200 KB, 1.5% on `varied.roze` |
| `Names.add` always inlined, with and without `word` as a function | 1.6% fewer instructions, no difference in time |
| Paths of several names in a function of their own | No difference |
| `--opt 3`, `--lto full` | No difference, 1% |
| `--pgo`, trained on other files | 3 to 5% faster: 8.4x on a file that it wasn't trained on. It links with `libclang-rt-18-dev` installed, which it didn't in phase 1 |

### Why not 10x
- 10x on `varied.roze` is 17.9 ms. Lexing takes 6.1 ms, which phase 1 tried hard to lower. **Without giving names their ids at all**, lexing and
  parsing still took 16.6 ms of 21.6. Names would have to cost a fifth of what they do.
- What is left is spread out: about 230 instructions for each token, of which 60 are in the lexer and 30 in the table of names. No other function has more than 7%.
  The instructions run at nearly 4 per cycle, so only doing less would help.
- **All memory held** would have to be 7.9 MB. The tree and 3 bytes for each token are 8.5 MB.
- **Reading** is the same as in phase 2: both sides have to branch on what each node is.

### Left to try
1. Hash names while lexing, where their bytes are in a register. See phase 1 for what stands in the way.
2. Files in parallel. The parser only shares the table of names.
3. Drop the tokens of a file once its spans aren't needed any more, or lex it again for an error message.
