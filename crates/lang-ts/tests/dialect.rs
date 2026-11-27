//! The dialect of a file by its name, and what the dialects change.

mod support;

use tx0_ts::{Dialect, JAVASCRIPT, TSX, TYPESCRIPT};

#[test]
fn dialects_by_extension() {
    for (path, dialect) in [
        ("a.js", Dialect::JAVASCRIPT),
        ("src/a.mjs", Dialect::JAVASCRIPT),
        ("a.cjs", Dialect::JAVASCRIPT),
        ("a.jsx", Dialect::JAVASCRIPT),
        ("a.ts", Dialect::TYPESCRIPT),
        ("a.mts", Dialect::TYPESCRIPT),
        ("a.cts", Dialect::TYPESCRIPT),
        ("C:\\src\\a.tsx", Dialect::TSX),
        ("a.d.ts", Dialect::DECLARATION),
        ("a.d.mts", Dialect::DECLARATION),
        ("a.d.cts", Dialect::DECLARATION),
        ("styles.d.css.ts", Dialect::DECLARATION),
        ("A.TS", Dialect::TYPESCRIPT),
    ] {
        assert_eq!(Dialect::from_path(path), Some(dialect), "{path}");
    }
    for path in ["a.json", "a", "d.ts.bak", "a.d", ".ts.x"] {
        assert_eq!(Dialect::from_path(path), None, "{path}");
    }
    assert_eq!(Dialect::from_path("d.ts"), Some(Dialect::TYPESCRIPT));
}

/// The same text means different things in different dialects.
#[test]
fn dialects_differ_where_the_languages_do() {
    let kinds = |text: &str, dialect: Dialect| {
        let tree = support::check(text.as_bytes(), dialect);
        assert!(tree.errors().is_empty(), "{}", support::error_list(&tree));
        tree.root().descendants().map(|node| TYPESCRIPT.kind_name(node.kind())).collect::<Vec<_>>().join(" ")
    };
    // A call with type arguments in TypeScript, two comparisons in JavaScript.
    assert!(kinds("f<T>(x);", Dialect::TYPESCRIPT).contains("CALL_EXPR NAME_REF TYPE_ARGS"));
    assert!(kinds("f<T>(x);", Dialect::JAVASCRIPT).contains("BINARY_EXPR BINARY_EXPR"));
    // A type assertion in TypeScript, an element with JSX.
    assert!(kinds("x = <T>y;", Dialect::TYPESCRIPT).contains("TYPE_ASSERTION"));
    assert!(kinds("x = <T>y</T>;", Dialect::TSX).contains("JSX_ELEMENT"));
    assert!(kinds("x = <T>y</T>;", Dialect::JAVASCRIPT).contains("JSX_ELEMENT"));
    // JavaScript files accept type annotations as the TypeScript compiler's parser does.
    assert!(kinds("let x: number = 1;", Dialect::JAVASCRIPT).contains("TYPE_ANNOTATION"));
    assert_eq!(JAVASCRIPT.name, "javascript");
    assert_eq!(TSX.name, "tsx");
}

/// In a module, `await` at the top level is an operator; in a script, a name.
#[test]
fn top_level_await_in_modules() {
    let kinds = |text: &str| {
        let tree = support::check(text.as_bytes(), Dialect::TYPESCRIPT);
        tree.root().descendants().map(|node| TYPESCRIPT.kind_name(node.kind())).collect::<Vec<_>>().join(" ")
    };
    assert!(kinds("export {};\nawait (x);").contains("AWAIT_EXPR"));
    assert!(kinds("await (x);").contains("CALL_EXPR"));
    assert!(kinds("import x from 'y';\nawait x;").contains("AWAIT_EXPR"));
}
