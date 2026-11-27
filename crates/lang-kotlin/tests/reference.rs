//! Agreement with the Kotlin compiler's parser on real code. `tests/reference/Oracle.kt`
//! counts, per file, what the compiler's parser finds: syntax errors, named functions,
//! classes and objects, properties, lambdas and calls. This test counts the same in our
//! trees and reports, per kind, how many the compiler found and how many of those we
//! found, and lists the files where the counts differ.
//!
//! The oracle's output is read from the file named by `TX0_KOTLIN_ORACLE`; see the comment
//! at the top of `Oracle.kt` for how to build and run it:
//!
//! ```text
//! java -cp oracle.jar:... OracleKt < paths.txt > oracle.tsv
//! TX0_KOTLIN_ORACLE=oracle.tsv cargo test --release --test reference -- --ignored --nocapture
//! ```

mod support;

use std::fs;

use tx0_kotlin::kind::*;
use tx0_syntax::SyntaxTree;

const KINDS: [&str; 6] =
    ["syntax errors", "named functions", "classes and objects", "properties", "lambdas", "calls"];

/// Our counts of what the oracle counts, in its order.
fn counts(tree: &SyntaxTree) -> [usize; 6] {
    let mut out = [tree.errors().len(), 0, 0, 0, 0, 0];
    for node in tree.root().descendants() {
        let slot = match node.kind() {
            FUN_DECL => 1,
            CLASS_DECL | OBJECT_DECL | ENUM_ENTRY => 2,
            PROPERTY_DECL if node.child(DESTRUCTURING).is_none() => 3,
            LAMBDA_EXPR => 4,
            CALL_EXPR => 5,
            _ => continue,
        };
        out[slot] += 1;
    }
    out
}

#[test]
#[ignore = "needs TX0_KOTLIN_ORACLE"]
fn counts_agree_with_the_compiler() {
    let path = std::env::var("TX0_KOTLIN_ORACLE").expect("TX0_KOTLIN_ORACLE names the oracle's output");
    let report = fs::read_to_string(path).expect("read the oracle's output");
    let mut theirs = [0usize; 6];
    let mut found = [0usize; 6];
    let mut ours_total = [0usize; 6];
    let (mut files, mut agreeing) = (0, 0);
    let mut shown = 0;
    for line in report.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let [numbers @ .., file] = fields.as_slice() else { continue };
        let Ok(expected) = numbers.iter().map(|n| n.parse::<usize>()).collect::<Result<Vec<_>, _>>() else {
            continue;
        };
        let Ok(text) = fs::read(file) else { continue };
        let tree = support::check(&text);
        let ours = counts(&tree);
        files += 1;
        if ours.as_slice() == expected.as_slice() {
            agreeing += 1;
        } else if shown < 30 {
            shown += 1;
            println!("{file}: compiler {expected:?}, tx0 {ours:?}");
        }
        for slot in 0..6 {
            theirs[slot] += expected[slot];
            found[slot] += ours[slot].min(expected[slot]);
            ours_total[slot] += ours[slot];
        }
    }
    println!("{files} files, {agreeing} with equal counts");
    for slot in 0..6 {
        #[allow(clippy::cast_precision_loss)]
        let recall = if theirs[slot] == 0 { 100.0 } else { found[slot] as f64 * 100.0 / theirs[slot] as f64 };
        println!("{}: compiler {}, tx0 {}, found {recall:.3} %", KINDS[slot], theirs[slot], ours_total[slot]);
    }
}
