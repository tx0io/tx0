//! Syntax fingerprints: stable under layout and plain comments, sensitive to every token
//! and directive, local to the statement that changed, and different between dialects.

mod support;

use support::check_clean;
use support::generate::{Program, Tok};
use tx0_fingerprint::Fingerprint;
use tx0_syntax::SyntaxFingerprint;
use tx0_testkit::{Rng, for_each_seed};
use tx0_ts::Dialect;

fn fingerprint(text: &str) -> SyntaxFingerprint {
    check_clean(text, Dialect::TYPESCRIPT).fingerprint()
}

fn items(text: &str) -> Vec<Fingerprint> {
    fingerprint(text).items.into_iter().map(|(_, fingerprint)| fingerprint).collect()
}

#[test]
fn reformatting_keeps_the_fingerprint() {
    let compact = "import {a} from 'm';\nfunction f(a:number,b:number):number{if(a>b){return a;}return b;}\n";
    let formatted = "// A module.\nimport { a } from 'm';\n\n/** The larger. */\nfunction f(a: number, b: number): number {\n  \
        if (a > b) {\n    return a;\n  } /* else */\n  return b;\n}\n";
    assert_eq!(fingerprint(compact), fingerprint(formatted));
}

/// A written semicolon is a token; one left to automatic insertion is not.
#[test]
fn a_written_semicolon_is_a_difference() {
    assert_ne!(fingerprint("let x = 1;\n"), fingerprint("let x = 1\n"));
}

#[test]
fn every_token_counts() {
    let base = fingerprint("function f(): number { return 1 + 2; }\n").file;
    for changed in [
        "function g(): number { return 1 + 2; }\n",
        "function f(): string { return 1 + 2; }\n",
        "function f(): number { return 1 - 2; }\n",
        "function f(): number { return 1 + 3; }\n",
        "function f(): number { return 1 + 0x2; }\n",
        "function f(): number { return (1 + 2); }\n",
        "function f(): number { return 1 >> 2; }\n",
        "async function f(): number { return 1 + 2; }\n",
    ] {
        assert_ne!(fingerprint(changed).file, base, "{changed}");
    }
}

#[test]
fn directives_count_and_comments_do_not() {
    let plain = items("let a = 1;\nlet b = 2;\n");
    let commented = items("// a comment\nlet a = 1;\nlet b = 2;\n");
    let directive = items("// @ts-ignore\nlet a = 1;\nlet b = 2;\n");
    assert_eq!(plain, commented);
    assert_ne!(plain[0], directive[0]);
    assert_eq!(plain[1], directive[1]);
    let reference = items("/// <reference types=\"node\" />\nlet a = 1;\nlet b = 2;\n");
    assert_ne!(plain[0], reference[0]);
}

#[test]
fn moving_a_statement_keeps_its_fingerprint() {
    let a = items("function f() { x(); }\nfunction g() { y(); }\n");
    let b = items("function g() { y(); }\nfunction f() { x(); }\n");
    assert_eq!((a[0], a[1]), (b[1], b[0]));
}

/// The same text can give different trees in different dialects, so their fingerprints
/// never collide.
#[test]
fn dialects_have_their_own_fingerprints() {
    let text = "let x = 1;\n";
    let ts = check_clean(text, Dialect::TYPESCRIPT).fingerprint();
    let js = check_clean(text, Dialect::JAVASCRIPT).fingerprint();
    let tsx = check_clean(text, Dialect::TSX).fingerprint();
    assert_ne!(ts.file, js.file);
    assert_ne!(ts.file, tsx.file);
    assert_ne!(js.file, tsx.file);
}

/// Renaming one identifier changes the fingerprint of its statement and of the file, and
/// of no other statement.
#[test]
fn an_edit_changes_only_its_statement() {
    const NAMES: [&str; 3] = ["a", "b", "x"];
    for_each_seed(500, |seed| {
        let mut rng = Rng::new(seed);
        let original = Program::random(seed, Dialect::TYPESCRIPT);
        let mut edited = original.clone();
        let victim = rng.index(edited.items.len());
        let names: Vec<usize> = (0..edited.items[victim].len())
            .filter(
                |&i| matches!(&edited.items[victim][i], Tok::Text(text) if NAMES.contains(&text.as_str())),
            )
            .collect();
        let Some(&at) = names.first() else { return };
        let Tok::Text(name) = &edited.items[victim][at] else { unreachable!() };
        let renamed = if name == "a" { "b" } else { "a" };
        edited.items[victim][at] = Tok::Text(renamed.to_owned());

        let before = fingerprint(&original.render(seed));
        let after = fingerprint(&edited.render(seed));
        assert_ne!(before.file, after.file);
        for (index, (old, new)) in before.items.iter().zip(&after.items).enumerate() {
            assert_eq!(old.1 == new.1, index != victim, "item {index}, edited {victim}");
        }
    });
}
