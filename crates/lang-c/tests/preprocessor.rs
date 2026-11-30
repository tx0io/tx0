//! Directives in the tree and which branches of conditional directives are parsed.

mod support;

use support::check_clean;
use tx0_c::C;
use tx0_c::kind::*;
use tx0_syntax::{SyntaxTree, TriviaClass};

/// The kinds of the top-level nodes.
fn top(tree: &SyntaxTree) -> Vec<&'static str> {
    tree.root().children().map(|node| C.kind_name(node.kind())).collect()
}

/// The texts of inactive trivia.
fn inactive(tree: &SyntaxTree) -> Vec<String> {
    tree.root()
        .tokens()
        .flat_map(|token| token.leading_trivia().collect::<Vec<_>>())
        .filter(|piece| piece.kind() == INACTIVE)
        .map(|piece| String::from_utf8_lossy(piece.text()).into_owned())
        .collect()
}

/// Names of the declared variables, in order.
fn declared(tree: &SyntaxTree) -> Vec<String> {
    tree.root()
        .descendants()
        .filter(|node| node.kind() == INIT_DECLARATOR)
        .filter_map(|node| node.descendants().find(|n| n.kind() == NAME))
        .map(|name| String::from_utf8_lossy(name.text()).into_owned())
        .collect()
}

#[test]
fn directives_are_items_at_the_top_level() {
    let tree = check_clean("#include <a.h>\n#define N 1\nint x;\n#pragma once\n");
    assert_eq!(top(&tree), ["INCLUDE_DIRECTIVE", "DEFINE_DIRECTIVE", "DECLARATION", "PRAGMA_DIRECTIVE"]);
    assert_eq!(tree.fingerprint().items.len(), 4);
}

#[test]
fn directives_stand_where_they_are() {
    let tree = check_clean("int f(void)\n{\n\tint x = 1\n#ifdef A\n\t\t+ 2\n#endif\n\t\t;\n\treturn x;\n}\n");
    // Each lands in the node that is open when the token after it is consumed.
    let ifdef = tree.root().descendants().find(|node| node.kind() == IFDEF_DIRECTIVE).unwrap();
    assert_eq!(C.kind_name(ifdef.parent().unwrap().kind()), "BINARY_EXPR");
    let endif = tree.root().descendants().find(|node| node.kind() == ENDIF_DIRECTIVE).unwrap();
    assert_eq!(C.kind_name(endif.parent().unwrap().kind()), "DECLARATION");
}

#[test]
fn a_directive_never_starts_or_ends_another_node() {
    let tree = check_clean("void f(void)\n{\n\tg();\n#define X\n}\n#undef X\nint y;\n");
    for node in tree.root().descendants() {
        let directive = C.kind_name(node.kind()).ends_with("_DIRECTIVE");
        for child in [node.first_child(), node.children().last()].into_iter().flatten() {
            if C.kind_name(child.kind()).ends_with("_DIRECTIVE") && !directive {
                assert!(node.kind() == TRANSLATION_UNIT || node.kind() == COMPOUND_STMT, "{node:?}");
            }
        }
    }
    assert_eq!(top(&tree), ["FUNCTION_DEF", "UNDEF_DIRECTIVE", "DECLARATION"]);
}

#[test]
fn known_conditions_decide() {
    let tree = check_clean(
        "#if 0\nnot C\n#endif\n#if 1\nint a;\n#else\nint b;\n#endif\n#ifdef __cplusplus\nextern \"C\" {\n#endif\n",
    );
    assert_eq!(declared(&tree), ["a"]);
    assert_eq!(inactive(&tree), ["\nnot C\n", "\nint b;\n", "\nextern \"C\" {\n"]);
    let tree = check_clean("#if !defined(__cplusplus) && 1\nint a;\n#elif X\nint b;\n#endif\n");
    assert_eq!(declared(&tree), ["a"]);
    let tree = check_clean("#if X > 2 && defined __cplusplus\nint a;\n#else\nint b;\n#endif\n");
    assert_eq!(declared(&tree), ["b"]);
    let tree = check_clean("#ifndef __ASSEMBLY__\nint a;\n#else\nmov %eax, %ebx\n#endif\n");
    assert_eq!(declared(&tree), ["a"]);
}

#[test]
fn self_contained_alternatives_are_all_parsed() {
    let tree = check_clean("#ifdef A\nint a;\n#elif defined(B)\nint b;\n#else\nint c;\n#endif\n");
    assert_eq!(declared(&tree), ["a", "b", "c"]);
    assert!(inactive(&tree).is_empty());
    let tree = check_clean("enum { X,\n#ifdef A\nY,\n#else\nZ,\n#endif\n};\n");
    assert_eq!(inactive(&tree).len(), 0);
}

#[test]
fn alternatives_that_split_a_construct_parse_the_first() {
    let text = "#ifdef A\nint f(int a)\n#else\nint f(void)\n#endif\n{\n\treturn 0;\n}\n";
    let tree = check_clean(text);
    assert_eq!(inactive(&tree), ["\nint f(void)\n"]);
    let text = "void g(int x)\n{\n#ifdef A\n\tif (x) {\n#else\n\tif (!x) {\n#endif\n\t\tx++;\n\t}\n}\n";
    let tree = check_clean(text);
    assert_eq!(inactive(&tree), ["\n\tif (!x) {\n"]);
    // An initializer split over the branches.
    let tree = check_clean("int x =\n#ifdef A\n1;\n#else\n2;\n#endif\n");
    assert_eq!(inactive(&tree), ["\n2;\n"]);
}

#[test]
fn a_construct_split_over_two_groups_reads_one_side_of_both() {
    // The first group reads `#if X`, so the second assumes `X` and leaves `#if !X` out.
    let text = "void f(int op)\n{\n#if X\n\tgo();\n#else\n\tswitch (op) {\n#endif\n\tcase 1:\n\t\tbreak;\n#if !X\n\t}\n#endif\n}\nint g;\n";
    let tree = check_clean(text);
    assert_eq!(inactive(&tree), ["\n\tswitch (op) {\n", "\n\t}\n"]);
    // The same with `#ifdef` and `#ifndef`.
    let text = "void f(int op)\n{\n#ifdef X\n\tgo();\n#else\n\tswitch (op) {\n#endif\n\tcase 1:\n\t\tbreak;\n#ifndef X\n\t}\n#endif\n}\n";
    let tree = check_clean(text);
    assert_eq!(inactive(&tree), ["\n\tswitch (op) {\n", "\n\t}\n"]);
    // Self-contained groups make no assumption: both `#if X` and `#if !X` are read.
    let tree = check_clean("#if X\nint a;\n#endif\n#if !X\nint b;\n#endif\n");
    assert_eq!(declared(&tree), ["a", "b"]);
}

#[test]
fn a_branch_that_cannot_follow_is_passed_over() {
    let text = "char t[] = {\n#ifdef ASCII\n1, 2\n#endif\n#ifdef EBCDIC\n3, 4\n#endif\n};\n";
    let tree = check_clean(text);
    assert_eq!(inactive(&tree), ["\n3, 4\n"]);
}

#[test]
fn nested_groups_are_decided_first() {
    let text = "#ifdef A\n#if 0\nx\n#endif\nint a;\n#else\nint b;\n#endif\n";
    let tree = check_clean(text);
    assert_eq!(declared(&tree), ["a", "b"]);
    assert_eq!(inactive(&tree), ["\nx\n"]);
}

#[test]
fn inactive_text_is_trivia_outside_the_fingerprint() {
    let a = check_clean("#if 0\nint x;\n#endif\nint y;\n");
    let b = check_clean("#if 0\nint   z ;\n#endif\nint y;\n");
    assert_eq!(a.fingerprint(), b.fingerprint());
    let piece =
        a.root().tokens().flat_map(|t| t.leading_trivia().collect::<Vec<_>>()).find(|p| p.kind() == INACTIVE);
    assert_eq!(piece.unwrap().class(), TriviaClass::Comment);
}

#[test]
fn unbalanced_groups_are_errors() {
    for text in ["#endif\n", "#else\n", "#if X\nint a;\n", "#if X\n#else\n#else\n#endif\n"] {
        assert!(!tx0_c::parse(text.as_bytes()).errors().is_empty(), "{text}");
    }
    // Errors in branches that are not read do not count.
    assert!(tx0_c::parse(b"#if 0\nchar c = '';\n#endif\n").errors().is_empty());
}

#[test]
fn macro_definitions() {
    let tree = check_clean("#define F(a, ...) g(a, __VA_ARGS__)\n#define G (x)\n");
    let define = tree.root().first_child().unwrap();
    let kinds: Vec<_> = define.children().map(|node| C.kind_name(node.kind())).collect();
    assert_eq!(kinds, ["NAME", "MACRO_PARAMS", "MACRO_BODY"]);
    let object = tree.root().children().nth(1).unwrap();
    let kinds: Vec<_> = object.children().map(|node| C.kind_name(node.kind())).collect();
    assert_eq!(kinds, ["NAME", "MACRO_BODY"]);
}
