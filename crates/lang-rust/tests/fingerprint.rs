//! Syntax fingerprints: stable under layout and comments, sensitive to every token, and
//! local to the item that changed.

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
    let compact = "use std::io;\nfn f(a:u8,b:u8)->u8{if a>b{return a;}b}\n";
    let formatted = "// A function.\nuse std::io;\n\n/// The larger.\nfn f(a: u8, b: u8) -> u8 {\n    \
        if a > b {\n        return a;\n    } /* else */\n    b\n}\n";
    assert_eq!(fingerprint(compact), fingerprint(formatted));
}

#[test]
fn every_token_counts() {
    let base = fingerprint("fn f() -> u8 { 1 + 2 }\n").file;
    for changed in [
        "fn g() -> u8 { 1 + 2 }\n",
        "fn f() -> u16 { 1 + 2 }\n",
        "fn f() -> u8 { 1 - 2 }\n",
        "fn f() -> u8 { 1 + 3 }\n",
        "fn f() -> u8 { 1 + 0x2 }\n",
        "fn f() -> u8 { (1 + 2) }\n",
        "fn f() -> u8 { 1 >> 2 }\n",
        "fn f() -> u8 { 1 > 2 }\n",
        "pub fn f() -> u8 { 1 + 2 }\n",
        "fn f() -> u8 { 1 + 2; }\n",
        "fn f<'a>() -> u8 { 1 + 2 }\n",
    ] {
        assert_ne!(fingerprint(changed).file, base, "{changed}");
    }
}

#[test]
fn comments_do_not_count() {
    let plain = items("struct A;\nstruct B;\n");
    let commented = items("// a comment\nstruct A;\n/// Doc.\nstruct B; /* trailing */\n");
    assert_eq!(plain, commented);
}

#[test]
fn moving_an_item_keeps_its_fingerprint() {
    let a = items("impl A { fn f() { x(); } }\nimpl B { fn g() { y(); } }\n");
    let b = items("impl B { fn g() { y(); } }\nimpl A { fn f() { x(); } }\n");
    // Each implementation and its function are items, in preorder.
    assert_eq!((a[0], a[1], a[2], a[3]), (b[2], b[3], b[0], b[1]));
}

/// An edit inside one method changes the fingerprint of that method and of the
/// implementation around it, and of no other item.
#[test]
fn an_edit_in_a_method_changes_only_that_method() {
    let before = fingerprint("impl A {\n    const X: u8 = 1;\n    fn f() { a(); }\n    fn g() { b(); }\n}\n");
    let after = fingerprint("impl A {\n    const X: u8 = 1;\n    fn f() { c(); }\n    fn g() { b(); }\n}\n");
    let changed: Vec<bool> = before.items.iter().zip(&after.items).map(|(old, new)| old.1 != new.1).collect();
    assert_eq!(changed, [true, false, true, false]);
}

/// Renaming one identifier changes the fingerprint of its top-level item and of the file,
/// and of no other top-level item.
#[test]
fn an_edit_changes_only_its_item() {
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

        let top = |program: &Program| {
            let tree = check_clean(&program.render(seed));
            let top: Vec<_> = tree.root().children().map(tx0_syntax::SyntaxNode::id).collect();
            let fingerprint = tree.fingerprint();
            let items: Vec<Fingerprint> =
                fingerprint.items.iter().filter(|(node, _)| top.contains(node)).map(|&(_, f)| f).collect();
            (fingerprint.file, items)
        };
        let (file_before, before) = top(&original);
        let (file_after, after) = top(&edited);
        assert_ne!(file_before, file_after);
        for (index, (old, new)) in before.iter().zip(&after).enumerate() {
            assert_eq!(old == new, index != victim, "item {index}, edited {victim}");
        }
    });
}
