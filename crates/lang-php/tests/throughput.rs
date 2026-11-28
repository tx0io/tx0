//! Lexing and parsing speed, reported in MB/s. Release builds must stay above a floor
//! far below what the parser reaches, so that only a real regression fails, not a busy
//! machine. `cargo test --release --test throughput -- --nocapture` shows the numbers.

mod support;

use std::time::{Duration, Instant};

use support::generate::Program;

/// Size of one file. Files are parsed one after another, as an editor or a build would.
const FILE_SIZE: usize = 64 << 10;

/// Generated statements and declarations, laid out with comments and line breaks.
fn generated(seed: &mut u64) -> String {
    let mut text = String::from("<?php\n");
    while text.len() < FILE_SIZE {
        let program = Program::random(*seed).render(*seed);
        text.push_str(program.strip_prefix("<?php\n").unwrap_or(&program));
        *seed += 1;
    }
    text
}

/// Handwritten code in the usual style: the snapshots, each closed with `?>` so that the
/// next opens again.
fn conventional() -> String {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots/");
    let mut body = String::new();
    for name in ["decl_classes.php", "expr_operators.php", "stmt_control.php", "string_interpolation.php"] {
        let text = std::fs::read_to_string(format!("{dir}{name}")).expect("read a snapshot");
        // What follows `__halt_compiler` is not code.
        body.push_str(text.split("__halt_compiler").next().unwrap_or(&text));
        body.push_str("\n?>\n");
    }
    let mut text = String::new();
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
            let tree = tx0_php::parse(file.as_bytes());
            assert!(
                tree.errors().is_empty(),
                "{}{}",
                support::error_list(&tree),
                file.get(tree.errors().first().map_or(0, |e| e.range.start as usize).saturating_sub(300)..)
                    .unwrap_or("")
                    .chars()
                    .take(400)
                    .collect::<String>()
            );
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
    let generated_speed = measure(&generated);
    let conventional_speed = measure(&conventional);
    println!("generated: {generated_speed:.0} MB/s, conventional: {conventional_speed:.0} MB/s");
    if !cfg!(debug_assertions) {
        assert!(generated_speed > 10.0 && conventional_speed > 10.0, "parsing got much slower");
    }
}
