//! Syntax fingerprints of Python files: stable under layout and plain comments, sensitive
//! to every token and to `# type: ignore`, and local to the definition that changed.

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
    let compact = "import os\ndef f(a, b):\n  if a > b:\n   return a\n  return [b, a,]\n";
    let formatted = "# Module comment.\nimport os\n\n\ndef f(a,  b):  # pick one\n\tif a > b:\n\t\treturn a\n\n\
        \t# done\n\treturn [\n\t\tb,\n# at the margin\n\t\ta,\n\t]\n";
    assert_eq!(fingerprint(compact), fingerprint(formatted));
    assert_eq!(fingerprint("x = 1 + \\\n    2\n"), fingerprint("x = 1 + 2"));
    assert_ne!(
        fingerprint("x = 1\n"),
        fingerprint("\"\"\"Docstring.\"\"\"\nx = 1\n"),
        "a docstring is a statement"
    );
}

/// Equal fingerprints mean equal token arrays, so statements separated by `;` differ from
/// statements on lines of their own, whose `NEWLINE` takes the place of the `;`.
#[test]
fn a_semicolon_is_not_a_newline() {
    assert_ne!(fingerprint("x = 1; y = 2\n"), fingerprint("x = 1\ny = 2\n"));
    assert_ne!(fingerprint("if x: pass\n"), fingerprint("if x:\n    pass\n"));
}

#[test]
fn every_token_counts() {
    let base = fingerprint("def f(x):\n    return x + 1\n").file;
    for changed in [
        "def g(x):\n    return x + 1\n",
        "def f(y):\n    return y + 1\n",
        "def f(x):\n    return x - 1\n",
        "def f(x):\n    return x + 2\n",
        "def f(x):\n    return x + 0x1\n",
        "def f(x):\n    return (x + 1)\n",
        "async def f(x):\n    return x + 1\n",
        "def f(x):\n    return x + 1,\n",
    ] {
        assert_ne!(fingerprint(changed).file, base, "{changed}");
    }
    let strings = ["'a'", "\"a\"", "r'a'", "b'a'", "'''a'''", "f'a'", "f'{a}'", "f'{a!r}'", "t'{a}'"];
    let prints: Vec<_> =
        strings.iter().map(|string| fingerprint(&format!("print({string})\n")).file).collect();
    for (i, a) in prints.iter().enumerate() {
        for b in &prints[i + 1..] {
            assert_ne!(a, b);
        }
    }
}

#[test]
fn type_ignore_counts_and_comments_do_not() {
    let plain = items("import a\nimport b\n");
    let commented = items("# imports\nimport a  # first\nimport b\n");
    let ignored = items("import a  # type: ignore\nimport b\n");
    assert_eq!(plain, commented);
    // A comment leads the token after it, so the directive belongs to the next line.
    assert_eq!(plain[0], ignored[0]);
    assert_ne!(plain[1], ignored[1]);
}

#[test]
fn moving_a_definition_keeps_its_fingerprint() {
    let a = items("def f():\n    x()\ndef g():\n    y()\n");
    let b = items("def g():\n    y()\ndef f():\n    x()\n");
    assert_eq!((a[0], a[1]), (b[1], b[0]));
}

/// Methods are items of their own, inside the item of their class, so an edit in a
/// method leaves the fingerprints of the other methods alone.
#[test]
fn an_edit_in_a_method_changes_the_method_and_its_class() {
    let before =
        items("class C:\n    def f(self):\n        return 1\n    def g(self):\n        return 2\nx = C()\n");
    let after =
        items("class C:\n    def f(self):\n        return 3\n    def g(self):\n        return 2\nx = C()\n");
    assert_eq!(before.len(), 4);
    assert_ne!(before[0], after[0], "the class");
    assert_ne!(before[1], after[1], "the edited method");
    assert_eq!(before[2], after[2], "the other method");
    assert_eq!(before[3], after[3], "the next statement");
}

/// Renaming one identifier changes the fingerprint of the top-level statement it is in,
/// and of the file, and of no other top-level statement.
#[test]
fn an_edit_changes_only_its_statement() {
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

        let top_level = |program: &Program| {
            let tree = check_clean(&program.render(seed));
            let fingerprint = tree.fingerprint();
            let root = tree.root().id();
            let statements: Vec<Fingerprint> = fingerprint
                .items
                .iter()
                .filter(|(node, _)| tree.node(*node).parent().is_some_and(|parent| parent.id() == root))
                .map(|&(_, fingerprint)| fingerprint)
                .collect();
            (fingerprint.file, statements)
        };
        let (before_file, before) = top_level(&original);
        let (after_file, after) = top_level(&edited);
        assert_ne!(before_file, after_file);
        assert_eq!(before.len(), after.len());
        let changed: Vec<usize> = (0..before.len()).filter(|&i| before[i] != after[i]).collect();
        assert_eq!(changed.len(), 1, "one top-level statement changes");
    });
}
