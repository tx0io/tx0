//! Syntax fingerprints of Go files: stable under layout and plain comments, sensitive to
//! every token and directive, and local to the declaration that changed.

mod support;

use support::check_clean;
use support::generate::{Program, Tok};
use tx0_fingerprint::Fingerprint;
use tx0_syntax::SyntaxFingerprint;
use tx0_testkit::{Rng, for_each_seed};

fn fingerprint(text: &str) -> SyntaxFingerprint {
    check_clean(text).fingerprint()
}

fn items(text: &str) -> Vec<Fingerprint> {
    fingerprint(text).items.into_iter().map(|(_, fingerprint)| fingerprint).collect()
}

#[test]
fn reformatting_keeps_the_fingerprint() {
    let compact = "package p\nimport \"fmt\"\nfunc f(a, b int) int { if a > b { return a; }; return b; }\n";
    let formatted = "// Package p.\npackage p\n\nimport \"fmt\"\n\n// f returns the larger.\n\
        func f(a, b int) int {\n\tif a > b {\n\t\treturn a\n\t} /* else */\n\treturn b\n}\n";
    assert_eq!(fingerprint(compact), fingerprint(formatted));
}

/// Equal fingerprints mean equal token arrays, so a statement that ends at `}` on the same
/// line, without a semicolon, differs from the same statement on a line of its own.
#[test]
fn a_missing_last_semicolon_is_a_difference() {
    let one_line = "package p\nfunc f() { return }\n";
    let two_lines = "package p\nfunc f() {\n\treturn\n}\n";
    assert_ne!(fingerprint(one_line), fingerprint(two_lines));
}

#[test]
fn written_and_inserted_semicolons_are_equal() {
    assert_eq!(
        fingerprint("package p; var x = 1; var y = 2;"),
        fingerprint("package p\nvar x = 1\nvar y = 2\n")
    );
}

#[test]
fn every_token_counts() {
    let base = fingerprint("package p\nfunc f() int { return 1 + 2 }\n").file;
    for changed in [
        "package q\nfunc f() int { return 1 + 2 }\n",
        "package p\nfunc g() int { return 1 + 2 }\n",
        "package p\nfunc f() int { return 1 - 2 }\n",
        "package p\nfunc f() int { return 1 + 3 }\n",
        "package p\nfunc f() int { return 1 + 0x2 }\n",
        "package p\nfunc f() int { return (1 + 2) }\n",
        "package p\nfunc f() uint { return 1 + 2 }\n",
    ] {
        assert_ne!(fingerprint(changed).file, base, "{changed}");
    }
}

#[test]
fn directives_count_and_comments_do_not() {
    let plain = items("package p\n\nfunc f() {}\n\nfunc g() {}\n");
    let commented = items("package p\n\n// f does nothing.\nfunc f() {}\n\nfunc g() {}\n");
    let directive = items("package p\n\n//go:noinline\nfunc f() {}\n\nfunc g() {}\n");
    assert_eq!(plain, commented);
    assert_ne!(plain[1], directive[1]);
    assert_eq!(plain[2], directive[2]);
    let build = items("//go:build linux\n\npackage p\n\nfunc f() {}\n\nfunc g() {}\n");
    assert_ne!(plain[0], build[0]);
    assert_eq!(plain[1..], build[1..]);
}

#[test]
fn moving_a_declaration_keeps_its_fingerprint() {
    let a = items("package p\nfunc f() { x() }\nfunc g() { y() }\n");
    let b = items("package p\nfunc g() { y() }\nfunc f() { x() }\n");
    assert_eq!((a[1], a[2]), (b[2], b[1]));
}

/// Renaming one identifier changes the fingerprint of its declaration and of the file,
/// and of no other declaration.
#[test]
fn an_edit_changes_only_its_declaration() {
    const NAMES: [&str; 3] = ["a", "b", "x"];
    for_each_seed(500, |seed| {
        let mut rng = Rng::new(seed);
        let original = Program::random(seed);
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
