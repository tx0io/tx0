//! Syntax fingerprints: stable under layout and comments, sensitive to every token and
//! directive, and local to the item that changed.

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
    let compact = "#include <a.h>\nint f(int a,int b){if(a>b){return a;}return b;}\n";
    let formatted = "// The larger.\n#include <a.h>\n\n/* Doc. */\nint\nf (int a, int b)\n{\n  if (a > b) {\n    \
        return a;\n  } /* else */\n  return \\\nb;\n}\n";
    assert_eq!(fingerprint(compact), fingerprint(formatted));
}

#[test]
fn every_token_counts() {
    let base = fingerprint("int f(void) { return 1 + 2; }\n").file;
    for changed in [
        "int g(void) { return 1 + 2; }\n",
        "long f(void) { return 1 + 2; }\n",
        "int f(void) { return 1 - 2; }\n",
        "int f(void) { return 1 + 3; }\n",
        "int f(void) { return 1 + 0x2; }\n",
        "int f(void) { return (1 + 2); }\n",
        "static int f(void) { return 1 + 2; }\n",
        "inline int f(void) { return 1 + 2; }\n",
        "__inline__ int f(void) { return 1 + 2; }\n",
        "int f(void) { return 1 + 2;; }\n",
        "#define X\nint f(void) { return 1 + 2; }\n",
    ] {
        assert_ne!(fingerprint(changed).file, base, "{changed}");
    }
}

#[test]
fn directives_count_and_comments_do_not() {
    assert_ne!(items("#define A 1\n"), items("#define A 2\n"));
    assert_ne!(items("#include <a.h>\n"), items("#include <b.h>\n"));
    assert_eq!(items("int x;\nint y;\n"), items("// a comment\nint x;\n/* doc */\nint y;\n"));
}

#[test]
fn moving_a_function_keeps_its_fingerprint() {
    let a = items("int f(void) { return 1; }\nint g(void) { return 2; }\n");
    let b = items("int g(void) { return 2; }\nint f(void) { return 1; }\n");
    assert_eq!((a[0], a[1]), (b[1], b[0]));
}

/// An edit inside one function changes the fingerprint of that function and of no other
/// item.
#[test]
fn an_edit_in_a_function_changes_only_that_function() {
    let before = fingerprint("int x;\nvoid f(void) { a(); }\n#define M 1\nvoid g(void) { b(); }\n");
    let after = fingerprint("int x;\nvoid f(void) { c(); }\n#define M 1\nvoid g(void) { b(); }\n");
    let changed: Vec<bool> = before.items.iter().zip(&after.items).map(|(old, new)| old.1 != new.1).collect();
    assert_eq!(changed, [false, true, false, false]);
}

/// Renaming one identifier changes the fingerprint of its top-level item and of the file,
/// and of no other item.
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
            let fingerprint = tree.fingerprint();
            let items: Vec<Fingerprint> = fingerprint.items.iter().map(|&(_, f)| f).collect();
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
