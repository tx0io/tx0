//! Syntax fingerprints: stable under layout and comments, sensitive to every token, and
//! local to the declaration that changed.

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
    let compact = "import java.util.*;\nclass A{int f(int a,int b){if(a>b){return a;}return b;}}\n";
    let formatted = "// A class.\nimport java.util.*;\n\n/** The larger. */\nclass A {\n  int f(int a, int b) {\n    \
        if (a > b) {\n      return a;\n    } /* else */\n    return b;\n  }\n}\n";
    assert_eq!(fingerprint(compact), fingerprint(formatted));
}

#[test]
fn every_token_counts() {
    let base = fingerprint("class A { int f() { return 1 + 2; } }\n").file;
    for changed in [
        "class B { int f() { return 1 + 2; } }\n",
        "class A { long f() { return 1 + 2; } }\n",
        "class A { int f() { return 1 - 2; } }\n",
        "class A { int f() { return 1 + 3; } }\n",
        "class A { int f() { return 1 + 0x2; } }\n",
        "class A { int f() { return (1 + 2); } }\n",
        "class A { int f() { return 1 >> 2; } }\n",
        "class A { int f() { return 1 > 2; } }\n",
        "class A { static int f() { return 1 + 2; } }\n",
        "class A { int f() { return 1 + 2;; } }\n",
    ] {
        assert_ne!(fingerprint(changed).file, base, "{changed}");
    }
}

/// A unicode escape is written text, and counts as such.
#[test]
fn escapes_count_as_written() {
    assert_ne!(fingerprint("class A { char c = 'A'; }\n"), fingerprint("class A { char c = '\\u0041'; }\n"));
}

#[test]
fn comments_do_not_count() {
    let plain = items("class A {}\nclass B {}\n");
    let commented = items("// a comment\nclass A {}\n/** Doc. */\nclass B {}\n");
    assert_eq!(plain, commented);
}

#[test]
fn moving_a_declaration_keeps_its_fingerprint() {
    let a = items("class A { void f() { x(); } }\nclass B { void g() { y(); } }\n");
    let b = items("class B { void g() { y(); } }\nclass A { void f() { x(); } }\n");
    // Each class and its method are items, in preorder.
    assert_eq!((a[0], a[1], a[2], a[3]), (b[2], b[3], b[0], b[1]));
}

/// An edit inside one method changes the fingerprint of that method and of the classes
/// around it, and of no other member.
#[test]
fn an_edit_in_a_method_changes_only_that_method() {
    let before = fingerprint("class A {\n  int x;\n  void f() { a(); }\n  void g() { b(); }\n}\n");
    let after = fingerprint("class A {\n  int x;\n  void f() { c(); }\n  void g() { b(); }\n}\n");
    let changed: Vec<bool> = before.items.iter().zip(&after.items).map(|(old, new)| old.1 != new.1).collect();
    assert_eq!(changed, [true, false, true, false]);
}

/// Renaming one identifier changes the fingerprint of its top-level declaration and of the
/// file, and of no other top-level declaration.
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
