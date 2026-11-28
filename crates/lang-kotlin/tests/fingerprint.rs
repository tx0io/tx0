//! Syntax fingerprints: stable under layout and comments where line breaks do not change
//! the meaning, sensitive to every token, and local to the declaration that changed.

mod support;

use support::check_clean;
use tx0_fingerprint::Fingerprint;
use tx0_syntax::SyntaxFingerprint;

fn fingerprint(text: &str) -> SyntaxFingerprint {
    check_clean(text).fingerprint()
}

fn items(text: &str) -> Vec<Fingerprint> {
    fingerprint(text).items.into_iter().map(|(_, fingerprint)| fingerprint).collect()
}

#[test]
fn reformatting_keeps_the_fingerprint() {
    let compact = "import a.b\nclass A{fun f(a:Int,b:Int):Int{if(a>b){return a}\nreturn b}}\n";
    let formatted = "// A class.\nimport a.b\n\n/** The larger. */\nclass A {\n    fun f(a: Int, b: Int): Int {\n        \
        if (a > b) {\n            return a\n        } /* else */\n        return b\n    }\n}\n";
    assert_eq!(fingerprint(compact), fingerprint(formatted));
}

#[test]
fn every_token_counts() {
    let base = fingerprint("class A { fun f() = 1 + 2 }\n").file;
    for changed in [
        "class B { fun f() = 1 + 2 }\n",
        "class A { fun g() = 1 + 2 }\n",
        "class A { fun f() = 1 - 2 }\n",
        "class A { fun f() = 1 + 3 }\n",
        "class A { fun f() = 1 + 0x2 }\n",
        "class A { fun f() = (1 + 2) }\n",
        "class A { fun f() = 1 >= 2 }\n",
        "class A { private fun f() = 1 + 2 }\n",
        "class A { fun f() = \"${1 + 2}\" }\n",
    ] {
        assert_ne!(fingerprint(changed).file, base, "{changed}");
    }
}

/// A line break that ends a statement changes the tree, and with it the fingerprint.
#[test]
fn line_breaks_that_end_statements_count() {
    assert_ne!(fingerprint("fun f() { a\n-b }\n"), fingerprint("fun f() { a - b }\n"));
    assert_ne!(fingerprint("fun f() { g\n(1) }\n"), fingerprint("fun f() { g(1) }\n"));
}

#[test]
fn comments_do_not_count() {
    let plain = items("class A\nclass B\n");
    let commented = items("// a comment\nclass A\n/** Doc. */\nclass B\n");
    assert_eq!(plain, commented);
}

#[test]
fn an_edit_changes_only_its_own_item() {
    let before = items("fun a() = 1\nclass B {\n    fun c() = 2\n    fun d() = 3\n}\nval e = 4\n");
    let after = items("fun a() = 1\nclass B {\n    fun c() = 2\n    fun d() = 30\n}\nval e = 4\n");
    assert_eq!(before.len(), after.len());
    let changed: Vec<usize> = (0..before.len()).filter(|&i| before[i] != after[i]).collect();
    // The class and its member `d` change; `a`, `c` and `e` do not.
    assert_eq!(changed.len(), 2, "{changed:?}");
}
