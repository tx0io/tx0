//! Which ways of defining tables and arrays may follow which.

use tx0_toml::{ErrorKind, Position, parse};

fn accepted(text: &str) {
    if let Err(error) = parse(text) {
        panic!("rejected {text:?}: {error}");
    }
}

fn rejected(text: &str, kind: ErrorKind, line: usize) {
    match parse(text) {
        Ok(document) => panic!("accepted {text:?} as {:?}", document.table()),
        Err(error) => {
            assert_eq!(error.kind(), kind, "{text:?}: {error}");
            assert_eq!(error.position().map(|p| p.line), Some(line), "{text:?}: {error}");
        }
    }
}

#[test]
fn keys_are_defined_once() {
    rejected("a = 1\na = 2", ErrorKind::DuplicateKey, 2);
    rejected("a = 1\n\"a\" = 2", ErrorKind::DuplicateKey, 2);
    rejected("'a' = 1\n\"\\u0061\" = 2", ErrorKind::DuplicateKey, 2);
    rejected("a.b = 1\na.b = 2", ErrorKind::DuplicateKey, 2);
    rejected("x = { a = 1, a = 2 }", ErrorKind::DuplicateKey, 1);
    rejected("[t]\na = 1\n[u]\n[t.a]", ErrorKind::Redefinition, 4);
    accepted("a = 1\nA = 2\n\"a \" = 3");
}

#[test]
fn headers_define_tables_once() {
    rejected("[a]\n[a]", ErrorKind::Redefinition, 2);
    rejected("[a.b]\n[a]\n[a]", ErrorKind::Redefinition, 3);
    rejected("[a]\n[a.b]\n[a.b]", ErrorKind::Redefinition, 3);
    rejected("[a]\nb = 1\n[a.b]", ErrorKind::Redefinition, 3);
    rejected("a = 1\n[a.b.c]", ErrorKind::Redefinition, 2);
    // A parent named by a header may be defined later, once.
    accepted("[a.b.c]\nx = 1\n[a]\ny = 2\n[a.b]\nz = 3");
    accepted("[a]\n[a.b]\n[a.c]");
}

#[test]
fn dotted_keys_define_tables_in_place() {
    // Dotted keys may extend what they created themselves, in the same table.
    accepted("a.b.c = 1\na.b.d = 2\na.e = 3");
    accepted("[t]\na.b = 1\na.c = 2");
    // A header may add tables below a table that dotted keys created, but not define it.
    accepted("[fruit]\napple.color = \"red\"\n[fruit.apple.texture]\nsmooth = true");
    accepted("[fruit]\napple.color = \"red\"\n[[fruit.apple.seeds]]\nsize = 2");
    rejected("[fruit]\napple.color = \"red\"\n[fruit.apple]", ErrorKind::Redefinition, 3);
    rejected("a.b = 1\n[a]", ErrorKind::Redefinition, 2);
    // Dotted keys may not reach into a table that a header defined.
    rejected("[a.b.c]\nz = 9\n[a]\nb.c.t = 1", ErrorKind::Redefinition, 4);
    // They may pass through a parent that is only named, which then counts as theirs.
    accepted("[a.b.c]\n[a]\nb.d = 1");
    rejected("[a.b.c]\n[a]\nb.d = 1\n[a.b]", ErrorKind::Redefinition, 4);
    // A value is not a table.
    rejected("a = false\na.b = true", ErrorKind::Redefinition, 2);
    rejected("a.b = 1\na.b.c = 2", ErrorKind::Redefinition, 2);
    rejected("a.b.c = 1\na.b = 2", ErrorKind::DuplicateKey, 2);
}

#[test]
fn inline_tables_are_complete() {
    rejected("a = {}\n[a.b]", ErrorKind::Redefinition, 2);
    rejected("a = {}\n[a]", ErrorKind::Redefinition, 2);
    rejected("a = { b = 1 }\na.c = 2", ErrorKind::Redefinition, 2);
    rejected("a = { b = {} }\n[[a.b]]", ErrorKind::Redefinition, 2);
    rejected("a.b = 0\na = {}", ErrorKind::DuplicateKey, 2);
    // Inside an inline table, its own dotted keys follow the same rules.
    accepted("a = { b.c = 1, b.d = 2 }");
    rejected("a = { b = { c = 1 }, b.d = 2 }", ErrorKind::Redefinition, 1);
    rejected("a = { b.c = 1, b = 2 }", ErrorKind::DuplicateKey, 1);
    rejected("a = { b = 1, b.c = 2 }", ErrorKind::Redefinition, 1);
    // A table inside an inline table is just as complete.
    rejected("a = { b = {} }\n[a.b]", ErrorKind::Redefinition, 2);
}

#[test]
fn arrays_of_tables_grow_only_by_headers() {
    accepted("[[a]]\nx = 1\n[[a]]\nx = 2");
    accepted("[[a]]\n[[a.b]]\n[a.b.c]\n[[a.b]]\n[a.b.c]");
    // A header below an array of tables goes into its last element.
    accepted("[[a]]\n[a.b]\n[[a]]\n[a.b]");
    rejected("a = []\n[[a]]", ErrorKind::Redefinition, 2);
    rejected("a = [{}]\n[[a]]", ErrorKind::Redefinition, 2);
    rejected("a = [{}]\n[a.b]", ErrorKind::Redefinition, 2);
    rejected("[a]\n[[a]]", ErrorKind::Redefinition, 2);
    rejected("[[a]]\n[a]", ErrorKind::Redefinition, 2);
    rejected("[[a]]\nb.c = 1\n[a.b]", ErrorKind::Redefinition, 3);
    // Each element starts afresh.
    accepted("[[a]]\nb.c = 1\n[[a]]\n[a.b]");
    rejected("[[a.b]]\n[a]\nb.y = 2", ErrorKind::Redefinition, 3);
    // An array of tables named through a parent fixes that parent as a table.
    accepted("[[a.b]]\n[a]\ny = 2");
    rejected("[[a.b]]\n[[a]]", ErrorKind::Redefinition, 2);
}

#[test]
fn errors_point_at_the_second_definition() {
    let error = parse("[a]\nx = 1\n\n  [a]").unwrap_err();
    assert_eq!(error.position(), Some(Position { line: 4, column: 3 }));
    assert_eq!(error.message(), "table `a` is defined twice");
    let error = parse("[t]\n\"a b\".c = 1\n\"a b\".c = 2").unwrap_err();
    assert_eq!(error.to_string(), "duplicate key `\"a b\".c` at line 3, column 7");
    let error = parse("a = { b = 1 }\na.c = 2").unwrap_err();
    assert_eq!(
        error.to_string(),
        "dotted keys cannot add to `a`, which is an inline table at line 2, column 1"
    );
}
