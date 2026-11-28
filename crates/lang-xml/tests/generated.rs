//! Properties of random input: any bytes give a valid tree that prints back to them, and
//! documents built from well-formed pieces parse without errors, with every element where
//! it was written.

mod support;

use support::{check, check_clean};
use tx0_testkit::{Gen, check as property};
use tx0_xml::kind::ELEMENT;

const PIECES: &[&str] = &[
    "<",
    ">",
    "</",
    "/>",
    "<a",
    "<b>",
    "</b>",
    "<?xml version=\"1.0\"?>",
    "<!--",
    "-->",
    "<!DOCTYPE r [",
    "]>",
    "<![CDATA[",
    "]]>",
    "x=\"",
    "'",
    "\"",
    "=",
    " ",
    "\n",
    "t",
    "&amp;",
    "&",
    "<ns:c>",
    "</ns:c>",
    "\u{feff}",
    "é",
    "\u{0}",
];

fn random(g: &mut Gen) -> Vec<u8> {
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
        let text = random(g);
        let tree = check(&text);
        assert_eq!(tree, tx0_xml::parse(&text), "parsing is deterministic");
    });
}

fn element(g: &mut Gen, out: &mut String, depth: u32) -> usize {
    const NAMES: &[&str] = &["item", "ns:value", "config", "a-b", "x.y"];
    let name = *g.pick(NAMES);
    out.push('<');
    out.push_str(name);
    for attr in ["id", "kind"].iter().take(g.int_in(0..=2usize)) {
        out.push(' ');
        out.push_str(attr);
        out.push_str("=\"v\"");
    }
    if g.ratio(1, 4) {
        out.push_str("/>");
        return 1;
    }
    out.push('>');
    let mut count = 1;
    for _ in 0..g.int_in(0..=3usize) {
        if depth < 6 && g.bool() {
            count += element(g, out, depth + 1);
        } else {
            out.push_str(g.pick(&["text", " a &lt; b ", "<![CDATA[<raw>]]>", "\n"]));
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
        let mut text = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<root xmlns:ns=\"urn:x\">");
        let mut count = 1;
        for _ in 0..g.int_in(0..=4usize) {
            count += element(g, &mut text, 0);
        }
        text.push_str("</root>\n");
        let tree = check_clean(&text);
        assert_eq!(tree.nodes().iter().filter(|n| n.kind == ELEMENT).count(), count, "{text}");
    });
}
