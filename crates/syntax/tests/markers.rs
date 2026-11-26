//! Event rewriting: precede, dissolve, extend and abandon, checked through dumps.

mod toy;

use toy::{ATOM, LIST, parse_with};
use tx0_syntax::{CompletedMarker, Parser};

fn shape(text: &str, grammar: fn(&mut Parser<'_>)) -> String {
    let tree = parse_with(text.as_bytes(), grammar);
    tree.validate().unwrap();
    assert_eq!(tree.print(), text.as_bytes());
    // Only the structure matters here: drop ranges and texts.
    tree.dump()
        .lines()
        .map(|line| {
            let indent = line.len() - line.trim_start().len();
            format!("{}{}", &line[..indent], line.trim_start().split(' ').next().unwrap())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn atom_node(p: &mut Parser<'_>) -> CompletedMarker {
    let m = p.start();
    p.bump();
    m.complete(p, LIST)
}

#[test]
fn precede_builds_left_nested_nodes() {
    let shape = shape("a b c", |p| {
        let mut done = atom_node(p);
        while p.at(ATOM) {
            let m = done.precede(p);
            p.bump();
            done = m.complete(p, LIST);
        }
    });
    assert_eq!(shape, "FILE\n  LIST\n    LIST\n      LIST\n        ATOM\n      ATOM\n    ATOM\n  EOF");
}

#[test]
fn dissolve_keeps_the_contents() {
    let shape = shape("a b c", |p| {
        atom_node(p);
        let middle = atom_node(p);
        atom_node(p);
        middle.dissolve(p);
    });
    assert_eq!(shape, "FILE\n  LIST\n    ATOM\n  ATOM\n  LIST\n    ATOM\n  EOF");
}

#[test]
fn dissolve_works_on_both_ends_of_precede() {
    let inner_removed = shape("a b", |p| {
        let inner = atom_node(p);
        let outer = inner.precede(p);
        p.bump();
        outer.complete(p, LIST);
        inner.dissolve(p);
    });
    assert_eq!(inner_removed, "FILE\n  LIST\n    ATOM\n    ATOM\n  EOF");
    let outer_removed = shape("a b", |p| {
        let inner = atom_node(p);
        let outer = inner.precede(p);
        p.bump();
        outer.complete(p, LIST).dissolve(p);
    });
    assert_eq!(outer_removed, "FILE\n  LIST\n    ATOM\n  ATOM\n  EOF");
}

#[test]
fn extend_absorbs_later_siblings() {
    let shape = shape("a b c d", |p| {
        let first = atom_node(p);
        atom_node(p);
        let third = atom_node(p);
        atom_node(p);
        first.extend_to(p, third);
    });
    assert_eq!(shape, "FILE\n  LIST\n    ATOM\n    LIST\n      ATOM\n    ATOM\n  LIST\n    ATOM\n  EOF");
}

#[test]
fn abandoned_markers_leave_no_node() {
    let shape = shape("a b", |p| {
        let outer = p.start();
        atom_node(p);
        p.bump();
        outer.abandon(p);
    });
    assert_eq!(shape, "FILE\n  LIST\n    ATOM\n  ATOM\n  EOF");
}

#[test]
fn empty_nodes_sit_before_the_next_token() {
    let tree = parse_with(b"a  b", |p| {
        p.bump();
        let empty = p.start();
        empty.complete(p, LIST);
        p.bump();
    });
    tree.validate().unwrap();
    let empty = tree.root().child(LIST).unwrap();
    assert_eq!(empty.text_range().to_range(), 3..3);
    assert!(empty.first_token().is_none());
}

#[test]
#[allow(clippy::redundant_closure_for_method_calls)]
fn leftover_tokens_become_an_error_node() {
    let shape = shape("a b", |p| p.bump());
    assert_eq!(shape, "FILE\n  ATOM\n  ERROR\n    ATOM\n  EOF\nerror");
}
