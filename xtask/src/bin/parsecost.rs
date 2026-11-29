//! Parsing alone on real trees, for `cargo xtask bench parse`: how many tokens, trivia
//! pieces, nodes and errors the parsers make of the files of some directories, a hash of
//! all of it, and the best parsing speed over some rounds.
//!
//! The hash changes whenever any parser produces a different tree, so it tells whether a
//! change to a lexer or parser that should only make it faster kept its output. Under
//! `perf stat`, a run with no rounds and one with some give the instructions of parsing
//! alone by difference.
//!
//! Usage: `parsecost [--rounds N] [--per-file] DIR...`

// Sizes become floating point only for the rate that is printed.
#![allow(clippy::cast_precision_loss)]

use std::fs;
use std::hint::black_box;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use tx0_rule::LanguagePack;
use tx0_syntax::SyntaxTree;

fn main() -> ExitCode {
    let Some(options) = Options::parse(std::env::args().skip(1)) else {
        eprintln!("usage: parsecost [--rounds N] [--per-file] DIR...");
        return ExitCode::FAILURE;
    };
    let packs = packs();
    let files = files(&options.dirs, &packs);
    let mut totals = Totals::default();
    for file in &files {
        let tree = (packs[file.pack].parse)(&file.text);
        let before = totals.hash;
        totals.add(&tree, file.text.len());
        if options.per_file {
            println!("{:016x} {}", totals.hash ^ before, file.path);
        }
    }
    println!(
        "files {} bytes {} tokens {} trivia {} nodes {} errors {} hash {:016x}",
        files.len(),
        totals.bytes,
        totals.tokens,
        totals.trivia,
        totals.nodes,
        totals.errors,
        totals.hash
    );
    if options.rounds > 0 {
        let mut best = f64::MAX;
        for _ in 0..options.rounds {
            let start = Instant::now();
            for file in &files {
                black_box((packs[file.pack].parse)(&file.text));
            }
            best = best.min(start.elapsed().as_secs_f64());
        }
        println!("parse {:.1} MB/s best of {}", totals.bytes as f64 / 1e6 / best, options.rounds);
    }
    ExitCode::SUCCESS
}

struct Options {
    rounds: usize,
    per_file: bool,
    dirs: Vec<PathBuf>,
}

impl Options {
    fn parse(args: impl Iterator<Item = String>) -> Option<Self> {
        let mut options = Self { rounds: 0, per_file: false, dirs: Vec::new() };
        let mut args = args.peekable();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--rounds" => options.rounds = args.next()?.parse().ok()?,
                "--per-file" => options.per_file = true,
                flag if flag.starts_with("--") => return None,
                dir => options.dirs.push(dir.into()),
            }
        }
        (!options.dirs.is_empty()).then_some(options)
    }
}

/// The packs of the `tx0` binary.
fn packs() -> Vec<LanguagePack> {
    let mut packs = vec![
        tx0_go_rules::pack(),
        tx0_python_rules::pack(),
        tx0_java_rules::pack(),
        tx0_c_rules::pack(),
        tx0_cpp_rules::pack(),
        tx0_php_rules::pack(),
        tx0_rust_rules::pack(),
        tx0_csharp_rules::pack(),
        tx0_kotlin_rules::pack(),
        tx0_html_rules::pack(),
        tx0_xml_rules::pack(),
    ];
    packs.extend(tx0_ts_rules::packs());
    packs.extend(tx0_sql_rules::packs());
    packs.extend(tx0_css_rules::packs());
    packs
}

struct File {
    pack: usize,
    path: String,
    text: Vec<u8>,
}

/// The files under `dirs` that some pack handles, in the order of their paths.
fn files(dirs: &[PathBuf], packs: &[LanguagePack]) -> Vec<File> {
    let mut files = Vec::new();
    let mut stack = dirs.to_vec();
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            stack.extend(fs::read_dir(&path).into_iter().flatten().flatten().map(|entry| entry.path()));
            continue;
        }
        let name = path.to_string_lossy().into_owned();
        let Some(pack) = packs.iter().position(|pack| pack.handles(&name)) else { continue };
        if let Ok(text) = fs::read(&path) {
            files.push(File { pack, path: name, text });
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files
}

/// The counts over all trees, and an FNV-1a hash of every token, trivia piece, node and
/// error in order.
struct Totals {
    bytes: usize,
    tokens: usize,
    trivia: usize,
    nodes: usize,
    errors: usize,
    hash: u64,
}

impl Default for Totals {
    fn default() -> Self {
        Self { bytes: 0, tokens: 0, trivia: 0, nodes: 0, errors: 0, hash: 0xcbf2_9ce4_8422_2325 }
    }
}

impl Totals {
    fn mix(&mut self, value: u64) {
        self.hash = (self.hash ^ value).wrapping_mul(0x0100_0000_01b3);
    }

    fn add(&mut self, tree: &SyntaxTree, bytes: usize) {
        self.bytes += bytes;
        self.tokens += tree.tokens().len();
        self.trivia += tree.trivia().len();
        self.nodes += tree.nodes().len();
        self.errors += tree.errors().len();
        for token in tree.tokens() {
            self.mix(
                u64::from(token.kind.raw()) | u64::from(token.start) << 16 | u64::from(token.trivia) << 40,
            );
        }
        for piece in tree.trivia() {
            self.mix(u64::from(piece.kind.raw()) | (piece.class as u64) << 16 | u64::from(piece.start) << 24);
        }
        for node in tree.nodes() {
            self.mix(u64::from(node.kind.raw()) | u64::from(node.subtree_end) << 16);
            self.mix(u64::from(node.first_token) | u64::from(node.end_token) << 32);
        }
        for error in tree.errors() {
            self.mix(u64::from(error.range.start) | u64::from(error.range.end) << 32);
            for byte in error.message.bytes() {
                self.mix(u64::from(byte));
            }
        }
    }
}
