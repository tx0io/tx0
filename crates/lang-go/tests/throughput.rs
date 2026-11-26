//! Lexing and parsing speed, reported in MB/s. Release builds must stay above a floor
//! far below what the parser reaches, so that only a real regression fails, not a busy
//! machine. `cargo test --release --test throughput -- --nocapture` shows the numbers.

mod support;

use std::time::{Duration, Instant};

use support::generate::{Program, Tok};

/// Size of one file. Files are parsed one after another, as an editor or a build would.
const FILE_SIZE: usize = 64 << 10;

/// Generated declarations, laid out with comments and line breaks.
fn generated(seed: &mut u64) -> String {
    let mut text = String::from("package p\n\n");
    while text.len() < FILE_SIZE {
        let program = Program::random(*seed);
        let declarations = Program {
            items: program
                .items
                .into_iter()
                .filter(|item| !matches!(&item[0], Tok::Text(t) if t == "package" || t == "import"))
                .collect(),
        };
        text.push_str(&declarations.render(*seed));
        *seed += 1;
    }
    text
}

/// Handwritten code in the usual style.
fn conventional() -> String {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots/");
    let mut body = String::new();
    for name in ["real_server.go", "real_pipeline.go", "stmt_switch.go", "expr_composite.go"] {
        let file = std::fs::read_to_string(format!("{dir}{name}")).expect("read a snapshot");
        let start = file.find("\nfunc ").or_else(|| file.find("\nvar ")).expect("a declaration");
        body.push_str(&file[start..]);
    }
    let mut text = String::from("package p\n");
    while text.len() < FILE_SIZE {
        text.push_str(&body);
    }
    text
}

/// Best of several rounds over all files, in MB/s.
fn measure(files: &[String]) -> f64 {
    let mut best = Duration::MAX;
    for _ in 0..5 {
        let start = Instant::now();
        for file in files {
            let tree = tx0_go::parse(file.as_bytes());
            assert!(tree.errors().is_empty(), "{}", support::error_list(&tree));
        }
        best = best.min(start.elapsed());
    }
    #[allow(clippy::cast_precision_loss)]
    let megabytes = files.iter().map(String::len).sum::<usize>() as f64 / 1e6;
    megabytes / best.as_secs_f64()
}

#[test]
fn throughput() {
    let count = if cfg!(debug_assertions) { 4 } else { 128 };
    let mut seed = 0;
    let generated: Vec<String> = (0..count).map(|_| generated(&mut seed)).collect();
    let conventional = vec![conventional(); count];
    for (name, files) in [("generated", generated), ("conventional", conventional)] {
        let rate = measure(&files);
        println!("{name}: {count} files of {} KiB at {rate:.0} MB/s", FILE_SIZE >> 10);
        if !cfg!(debug_assertions) {
            assert!(rate > 20.0, "{name}: {rate:.0} MB/s is below the floor");
        }
    }
}
