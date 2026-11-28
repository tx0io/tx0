//! Name resolution of local variables: each use names the binding it refers to.

use tx0_rust::kind::{NAME, PATH_EXPR};
use tx0_rust_rules::scope::Scopes;
use tx0_syntax::SyntaxNode;

/// For each path expression of a single name, in text order: the name and the line of the
/// binding it resolves to, or `None`.
fn resolved(text: &str) -> Vec<(String, Option<usize>)> {
    let tree = tx0_rust::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "{:?}", tree.errors());
    let scopes = Scopes::new(&tree);
    let line = |node: SyntaxNode<'_>| text[..node.text_range().start as usize].matches('\n').count() + 1;
    tree.root()
        .descendants()
        .filter(|n| n.kind() == PATH_EXPR && n.text().iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_'))
        .map(|n| {
            let name = String::from_utf8_lossy(n.text()).into_owned();
            let target = scopes.binding_of(n).map(|b| line(tree.node(b.decl)));
            (name, target)
        })
        .collect()
}

fn pairs(list: &[(&str, Option<usize>)]) -> Vec<(String, Option<usize>)> {
    list.iter().map(|(n, l)| ((*n).to_owned(), *l)).collect()
}

#[test]
fn let_bindings_shadow_and_start_after_their_statement() {
    let text = "fn f(x: u8) -> u8 {\n    let x = x + 1;\n    let y = x;\n    y\n}\n";
    assert_eq!(resolved(text), pairs(&[("x", Some(1)), ("x", Some(2)), ("y", Some(3))]));
}

#[test]
fn patterns_bind_in_their_arm_loop_and_condition() {
    let text = "fn f(o: Option<u8>, v: Vec<u8>) {\n    match o {\n        Some(n) => g(n),\n        None => g(0),\n    }\n    \
        for item in v {\n        g(item);\n    }\n    if let Some(o) = o {\n        g(o);\n    }\n    g(o);\n}\n";
    assert_eq!(
        resolved(text),
        pairs(&[
            ("o", Some(1)),
            ("g", None),
            ("n", Some(3)),
            ("g", None),
            ("v", Some(1)),
            ("g", None),
            ("item", Some(6)),
            ("o", Some(1)),
            ("g", None),
            ("o", Some(9)),
            ("g", None),
            ("o", Some(1)),
        ])
    );
}

#[test]
fn closures_see_their_parameters_and_the_locals_around_them() {
    let text = "fn f(k: u8) {\n    let add = |a| a + k;\n    add(1);\n}\n";
    assert_eq!(resolved(text), pairs(&[("a", Some(2)), ("k", Some(1)), ("add", Some(2))]));
}

#[test]
fn nested_functions_do_not_see_outer_locals() {
    let text = "fn f() {\n    let x = 1;\n    fn g() -> u8 {\n        x\n    }\n    x;\n}\n";
    assert_eq!(resolved(text), pairs(&[("x", None), ("x", Some(2))]));
}

#[test]
fn uppercase_names_in_patterns_are_constants() {
    let text = "fn f(v: u8) {\n    match v {\n        MAX => g(MAX),\n        other => g(other),\n    }\n}\n";
    let result = resolved(text);
    assert_eq!(result[2], ("MAX".to_owned(), None));
    assert_eq!(result[4], ("other".to_owned(), Some(4)));
    let tree = tx0_rust::parse(text.as_bytes());
    let scopes = Scopes::new(&tree);
    let names: Vec<_> = tree
        .root()
        .descendants()
        .filter(|n| n.kind() == NAME)
        .filter(|n| scopes.declared(*n).is_some())
        .collect();
    assert_eq!(names.len(), 2, "`v` and `other` are bindings, `MAX` is not");
}
