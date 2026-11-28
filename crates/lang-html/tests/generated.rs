//! Properties of random input: any bytes give a valid tree that prints back to them, and
//! documents built from well-formed pieces parse without errors, with every element where
//! it was written.

mod support;

use support::{check, check_clean};
use tx0_html::kind::{ELEMENT, END_TAG};
use tx0_testkit::{Gen, check as property};

/// Pieces of markup, valid and invalid, that random input is assembled from.
const PIECES: &[&str] = &[
    "<",
    ">",
    "</",
    "/>",
    "<div",
    "<p>",
    "</p>",
    "<li>",
    "<br>",
    "<!--",
    "-->",
    "<!DOCTYPE html>",
    "<script>",
    "</script>",
    "<style>",
    "</style>",
    "<textarea>",
    "<svg>",
    "</svg>",
    "<path/>",
    "a=\"",
    "'",
    "\"",
    "=",
    " ",
    "\n",
    "x",
    "&amp;",
    "<![CDATA[",
    "]]>",
    "<?xml?>",
    "</div>",
    "<table>",
    "<td>",
    "<tr>",
    "</table>",
    "\u{feff}",
    "é",
    "\u{0}",
];

fn random_markup(g: &mut Gen) -> Vec<u8> {
    let mut out = Vec::new();
    for _ in 0..g.int_in(0..=60usize) {
        if g.ratio(1, 8) {
            out.extend(g.bytes(0..=4));
        } else {
            out.extend_from_slice(g.pick(PIECES).as_bytes());
        }
    }
    out
}

#[test]
fn any_input_gives_a_valid_tree() {
    property("any input gives a valid tree", 2_000, |g| {
        let text = random_markup(g);
        let tree = check(&text);
        assert_eq!(tree, tx0_html::parse(&text), "parsing is deterministic");
    });
}

/// A random tree of elements with explicit end tags.
fn element(g: &mut Gen, out: &mut String, depth: u32) -> usize {
    const NAMES: &[&str] = &["div", "span", "section", "em", "custom-el", "article", "b"];
    let name = *g.pick(NAMES);
    out.push('<');
    out.push_str(name);
    for _ in 0..g.int_in(0..=2usize) {
        out.push_str(g.pick(&[" class=\"a b\"", " id=x", " hidden", " data-v='1'"]));
    }
    out.push('>');
    let mut count = 1;
    for _ in 0..g.int_in(0..=3usize) {
        if depth < 6 && g.bool() {
            count += element(g, out, depth + 1);
        } else {
            out.push_str(g.pick(&["text", " more text ", "a &lt; b", "\n"]));
        }
    }
    out.push_str("</");
    out.push_str(name);
    out.push('>');
    count
}

#[test]
fn well_formed_documents_parse_as_written() {
    property("well-formed documents parse as written", 1_000, |g| {
        let mut text = String::from("<!doctype html>\n");
        let mut count = 0;
        for _ in 0..g.int_in(1..=4usize) {
            count += element(g, &mut text, 0);
        }
        let tree = check_clean(&text);
        let elements = tree.nodes().iter().filter(|n| n.kind == ELEMENT).count();
        let ends = tree.nodes().iter().filter(|n| n.kind == END_TAG).count();
        assert_eq!((elements, ends), (count, count), "{text}");
    });
}
