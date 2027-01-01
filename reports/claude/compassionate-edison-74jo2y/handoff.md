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
