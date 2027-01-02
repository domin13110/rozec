#![feature(rustc_private)]
extern crate rustc_ast;
extern crate rustc_driver;
extern crate rustc_errors;
extern crate rustc_lexer;
extern crate rustc_parse;
extern crate rustc_session;
extern crate rustc_span;

mod shape;
mod tree;
mod varied;

use rustc_ast::{mut_visit::MutVisitor, visit::Visitor};
use rustc_parse::lexer::StripTokens;
use rustc_session::parse::ParseSess;
use rustc_span::FileName;
use std::hint::black_box;
use std::time::Instant;

#[repr(C)]
struct MallInfo2 {
    arena: usize, ordblks: usize, smblks: usize, hblks: usize, hblkhd: usize,
    usmblks: usize, fsmblks: usize, uordblks: usize, fordblks: usize, keepcost: usize,
}
unsafe extern "C" {
    fn mallinfo2() -> MallInfo2;
    fn mallopt(param: i32, value: i32) -> i32;
}
fn live() -> usize {
    let m = unsafe { mallinfo2() };
    m.uordblks + m.hblkhd
}

fn skip_str(b: &[u8], mut i: usize) -> usize {
    i += 1;
    while b[i] != b'"' {
        i += if b[i] == b'\\' { 2 } else { 1 };
    }
    i + 1
}
fn skip_tick(b: &[u8], mut i: usize) -> usize {
    i += 1;
    while b[i] != b'`' {
        match b[i] {
            b'\\' => i += 2,
            b'{' => i = skip_hole(b, i),
            _ => i += 1,
        }
    }
    i + 1
}
fn skip_hole(b: &[u8], mut i: usize) -> usize {
    i += 1;
    while b[i] != b'}' {
        match b[i] {
            b'"' => i = skip_str(b, i),
            b'`' => i = skip_tick(b, i),
            b'{' => i = skip_hole(b, i),
            _ => i += 1,
        }
    }
    i + 1
}

fn to_common(src: &str) -> String {
    let code = &src[..src.find("\n/*").map_or(src.len(), |p| p + 1)];
    let b = code.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let end = if b[i..].starts_with(b"//") {
            i + b[i..].iter().position(|c| *c == b'\n').unwrap_or(b.len() - i)
        } else if b[i] == b'"' {
            skip_str(b, i)
        } else if b[i] == b'`' {
            let end = skip_tick(b, i);
            out.push(b'"');
            out.extend(b[i + 1..end - 1].iter().map(|c| if matches!(c, b'"' | b'\\' | b'`') { b'_' } else { *c }));
            out.push(b'"');
            i = end;
            continue;
        } else {
            i + 1
        };
        out.extend_from_slice(&b[i..end]);
        i = end;
    }
    String::from_utf8(out).unwrap()
}

fn generate(from: &str, to: &str) {
    let mut paths: Vec<_> = std::fs::read_dir(from).unwrap().map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "roze")).collect();
    paths.sort();
    let files: Vec<String> = paths.iter().map(|p| std::fs::read_to_string(p).unwrap().replace("\r\n", "\n")).collect();
    std::fs::create_dir_all(to).unwrap();
    let mut real = String::new();
    while real.len() < 8 << 20 {
        files.iter().for_each(|f| { real.push_str(f); real.push('\n') });
    }
    let mut common = String::new();
    let mut round = 0;
    while common.len() < 4 << 20 {
        for (i, f) in files.iter().enumerate() {
            common.push_str(&format!("fn file_{i}_{round}() {{\n{}\n}}\n", to_common(f)));
        }
        round += 1;
    }
    std::fs::write(format!("{to}/real.roze"), real).unwrap();
    std::fs::write(format!("{to}/common.roze"), common).unwrap();
}

/// Rust that doesn't repeat itself: rustc's own source, until it is 12 MB.
fn rust(dir: &std::path::Path, out: &mut String) {
    let mut paths: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    paths.sort();
    for p in paths {
        if out.len() > 12_000_000 {
            return;
        } else if p.is_dir() {
            rust(&p, out);
        } else if p.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(p).unwrap();
            // A script's first line is only allowed at the start of a file.
            if !text.starts_with("#!/") {
                out.push_str(&text);
                out.push('\n');
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args[1] == "gen" {
        generate(&args[2], &args[3]);
        let mut out = String::new();
        rust(std::path::Path::new(&args[4]), &mut out);
        std::fs::write(format!("{}/rust.rs", args[3]), out).unwrap();
        let mut out = String::new();
        varied::write(std::path::Path::new(&args[4]), &mut out);
        return std::fs::write(format!("{}/varied.roze", args[3]), out).unwrap();
    }
    if args[1] == "shapes" {
        return shape::rewrite(&args[2]);
    }
    // Big blocks stay on the heap, so that pages are warm after the first iteration.
    unsafe { mallopt(-3, 1 << 30); mallopt(-1, i32::MAX); }
    let src = std::fs::read_to_string(&args[2]).unwrap();
    let iterations: usize = args.get(3).map_or(15, |n| n.parse().unwrap());
    let (mut times, mut bytes, mut note, mut counts) = (Vec::new(), 0, String::new(), String::new());
    for _ in 0..iterations {
        match args[1].as_str() {
            "lex" => {
                let start = Instant::now();
                let (mut n, mut code) = (0u64, 0u64);
                for t in rustc_lexer::tokenize(&src, rustc_lexer::FrontmatterAllowed::No) {
                    n += 1;
                    use rustc_lexer::TokenKind::*;
                    code += !matches!(t.kind, Whitespace | LineComment { .. } | BlockComment { .. }) as u64;
                    black_box(&t);
                }
                times.push(start.elapsed().as_nanos() as u64);
                note = format!("tokens={n} without_trivia={code} token_size={}", size_of::<rustc_lexer::Token>());
            }
            mode => rustc_span::create_session_globals_then(rustc_span::edition::Edition::Edition2024, &[], None, || {
                let psess = ParseSess::new();
                // Hashes the source (MD5) and finds its lines, which rozec doesn't do, so it isn't timed.
                // Below, rustc finds this file again by its name and ignores the empty text.
                let name = FileName::anon_source_code(&src[..1]);
                psess.source_map().new_source_file(name.clone(), src.clone());
                let before = live();
                let start = Instant::now();
                if mode == "stream" {
                    let r = rustc_parse::unwrap_or_emit_fatal(rustc_parse::source_str_to_stream(&psess, name, String::new(), None));
                    times.push(start.elapsed().as_nanos() as u64);
                    bytes = live() - before;
                    note = format!("trees={}", r.len());
                    black_box(r);
                } else {
                    let mut p = rustc_parse::unwrap_or_emit_fatal(
                        rustc_parse::new_parser_from_source_str(&psess, name, String::new(), StripTokens::Nothing));
                    let mut krate = p.parse_crate_mod().unwrap_or_else(|e| { e.emit(); std::process::exit(1) });
                    times.push(start.elapsed().as_nanos() as u64);
                    let with_tokens = live() - before;
                    drop(p);
                    bytes = live() - before;
                    let mut walk = tree::Walk::default();
                    let start = Instant::now();
                    walk.visit_crate(black_box(&krate));
                    let walked = start.elapsed().as_nanos() as u64;
                    if mode == "walk" {
                        *times.last_mut().unwrap() = walked;
                    }
                    if mode == "count" && counts.is_empty() {
                        let mut count = tree::Count::default();
                        count.visit_crate(&krate);
                        for ((kind, len), n) in count.0 {
                            counts.push_str(&format!("{n:>8} {kind} {len}\n"));
                        }
                    }
                    let (items, errors) = (krate.items.len(), psess.dcx().has_errors().is_some());
                    let all = live();
                    tree::DropTokens.visit_crate(&mut krate);
                    let without_tokens = live();
                    drop(krate);
                    // What is left now are the names, and the spans that don't fit in 8 bytes.
                    let tree = without_tokens - live();
                    note = format!("heap_with_tokens={with_tokens} tokens_in_tree={} tree={tree} nodes={} tree_per_node={:.1} items={items} errors={errors}",
                        all - without_tokens, walk.nodes, tree as f64 / walk.nodes as f64);
                }
            }),
        }
    }
    print!("{counts}");
    times.sort();
    let mbps = |ns: u64| src.len() as f64 * 1000.0 / ns as f64;
    println!("{} {} source={} min_ns={} median_ns={} min={:.1}MB/s median={:.1}MB/s heap={} heap_per_source_byte={:.2} {note}",
        args[1], args[2], src.len(), times[0], times[times.len() / 2], mbps(times[0]), mbps(times[times.len() / 2]),
        bytes, bytes as f64 / src.len() as f64);
}
