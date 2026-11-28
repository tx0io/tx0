//! Properties of random input: any bytes give a valid tree that prints back to them, in
//! every dialect, and stylesheets built from well-formed pieces parse without errors.

mod support;

use support::{check_clean, check_in};
use tx0_css::Dialect;
use tx0_css::kind::{DECLARATION, RULE};
use tx0_testkit::{Gen, check as property};

const PIECES: &[&str] = &[
    "a",
    "{",
    "}",
    "(",
    ")",
    "[",
    "]",
    ";",
    ":",
    ",",
    ".",
    "#",
    "#{",
    "@{",
    "$x",
    "@media",
    "url(",
    "url(\"x\")",
    "\"",
    "'",
    "/*",
    "*/",
    "//",
    "\n",
    " ",
    "!important",
    "1px",
    "50%",
    "-",
    "+",
    ">",
    "~",
    "*",
    "&",
    "\\",
    "<!--",
    "-->",
    "u+00ff",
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
        for dialect in [Dialect::CSS, Dialect::SCSS, Dialect::LESS] {
            let tree = check_in(&text, dialect);
            assert_eq!(tree, tx0_css::parse(&text, dialect), "parsing is deterministic");
        }
    });
}

fn rule(g: &mut Gen, out: &mut String, depth: u32) -> (usize, usize) {
    const SELECTORS: &[&str] =
        &["a", ".card", "#main", "ul > li", "a:hover", "input[type=\"text\"]", "p::before", "h1, h2"];
    const DECLARATIONS: &[&str] = &[
        "color: red",
        "margin: 0 auto",
        "width: calc(100% - 2rem)",
        "font: 12px/1.5 sans-serif",
        "background: url(a.png) no-repeat",
        "--gap: 4px",
        "padding: var(--gap) !important",
    ];
    out.push_str(g.pick(SELECTORS));
    out.push_str(" {\n");
    let (mut rules, mut declarations) = (1, 0);
    for _ in 0..g.int_in(0..=4usize) {
        if depth < 4 && g.ratio(1, 4) {
            let (r, d) = rule(g, out, depth + 1);
            rules += r;
            declarations += d;
        } else {
            out.push_str("  ");
            out.push_str(g.pick(DECLARATIONS));
            out.push_str(";\n");
            declarations += 1;
        }
    }
    out.push_str("}\n");
    (rules, declarations)
}

#[test]
fn well_formed_stylesheets_parse_as_written() {
    property("well-formed stylesheets parse as written", 1_000, |g| {
        let mut text = String::new();
        let (mut rules, mut declarations) = (0, 0);
        for _ in 0..g.int_in(1..=4usize) {
            let (r, d) = rule(g, &mut text, 0);
            rules += r;
            declarations += d;
        }
        let tree = check_clean(&text);
        let count = |kind| tree.nodes().iter().filter(|n| n.kind == kind).count();
        assert_eq!((count(RULE), count(DECLARATION)), (rules, declarations), "{text}");
    });
}
