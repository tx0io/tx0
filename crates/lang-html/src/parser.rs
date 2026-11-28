//! The HTML grammar: elements nest as the tree construction of the HTML standard nests
//! them, simplified to what an analyzer needs.
//!
//! An element's content runs until its end tag, until an end tag of an element around it,
//! which closes it implicitly, or until a start tag that closes it implicitly by the rules
//! for optional end tags: a `p` before a block, an `li` before the next `li`, a cell before
//! the next cell or row, and so on. Void elements have no content. `/>` closes an element
//! inside `svg` and `math` and an element of no known HTML name; on HTML elements it is
//! ignored, as browsers ignore it. An end tag that closes nothing is an ERROR node.
//! Nesting deeper than [`MAX_DEPTH`] stays flat, so deep input cannot exhaust the stack.

use tx0_syntax::{Parser, SyntaxKind};

use crate::kind::*;

/// Nesting limit for elements.
const MAX_DEPTH: u32 = 1024;

pub(crate) fn document(p: &mut Parser<'_>) {
    let mut open: Vec<Vec<u8>> = Vec::new();
    while !p.at_eof() {
        content(p, &mut open, false);
    }
}

/// HTML elements by name, current and obsolete, for telling custom and foreign elements
/// from HTML ones.
pub const HTML_ELEMENTS: &[&str] = &[
    "a",
    "abbr",
    "address",
    "area",
    "article",
    "aside",
    "audio",
    "b",
    "base",
    "bdi",
    "bdo",
    "blockquote",
    "body",
    "br",
    "button",
    "canvas",
    "caption",
    "cite",
    "code",
    "col",
    "colgroup",
    "data",
    "datalist",
    "dd",
    "del",
    "details",
    "dfn",
    "dialog",
    "div",
    "dl",
    "dt",
    "em",
    "embed",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hgroup",
    "hr",
    "html",
    "i",
    "iframe",
    "img",
    "input",
    "ins",
    "kbd",
    "label",
    "legend",
    "li",
    "link",
    "main",
    "map",
    "mark",
    "menu",
    "meta",
    "meter",
    "nav",
    "noscript",
    "object",
    "ol",
    "optgroup",
    "option",
    "output",
    "p",
    "param",
    "picture",
    "pre",
    "progress",
    "q",
    "rp",
    "rt",
    "ruby",
    "s",
    "samp",
    "script",
    "search",
    "section",
    "select",
    "slot",
    "small",
    "source",
    "span",
    "strong",
    "style",
    "sub",
    "summary",
    "sup",
    "table",
    "tbody",
    "td",
    "template",
    "textarea",
    "tfoot",
    "th",
    "thead",
    "time",
    "title",
    "tr",
    "track",
    "u",
    "ul",
    "var",
    "video",
    "wbr",
    "center",
    "font",
    "big",
    "strike",
    "tt",
    "frame",
    "frameset",
    "noframes",
    "marquee",
    "blink",
    "applet",
    "acronym",
    "basefont",
    "dir",
    "isindex",
    "keygen",
    "listing",
    "xmp",
    "plaintext",
    "nobr",
    "noembed",
    "rb",
    "rtc",
    "spacer",
    "bgsound",
    "image",
];

/// Start tags that close an open `p`.
const CLOSES_P: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "details",
    "dialog",
    "div",
    "dl",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hgroup",
    "hr",
    "main",
    "menu",
    "nav",
    "ol",
    "p",
    "pre",
    "search",
    "section",
    "table",
    "ul",
    "li",
    "dd",
    "dt",
    "listing",
    "xmp",
    "plaintext",
    "center",
    "dir",
];

fn listed(list: &[&str], name: &[u8]) -> bool {
    list.iter().any(|item| item.as_bytes() == name)
}

/// Whether a start tag `next` closes the open element `current` without an end tag.
fn closes(current: &[u8], next: &[u8]) -> bool {
    let next_is = |names: &[&str]| listed(names, next);
    match current {
        b"p" => next_is(CLOSES_P),
        b"li" => next == b"li",
        b"dt" | b"dd" => next_is(&["dt", "dd"]),
        b"option" => next_is(&["option", "optgroup", "hr"]),
        b"optgroup" => next == b"optgroup" || next == b"hr",
        b"tr" => next_is(&["tr", "tbody", "thead", "tfoot"]),
        b"td" | b"th" => next_is(&["td", "th", "tr", "tbody", "thead", "tfoot"]),
        b"thead" | b"tbody" | b"tfoot" => next_is(&["tbody", "thead", "tfoot"]),
        b"colgroup" => next != b"col" && next != b"template",
        b"caption" => next_is(&["tr", "tbody", "thead", "tfoot", "colgroup", "col", "td", "th"]),
        b"rb" | b"rt" | b"rp" => next_is(&["rb", "rt", "rtc", "rp"]),
        b"rtc" => next_is(&["rb", "rtc"]),
        b"head" => next == b"body" || next == b"frameset",
        _ => false,
    }
}

/// The lowercase tag name after the current `<` or `</`.
fn name_after(p: &Parser<'_>) -> Vec<u8> {
    if p.nth_at(1, TAG_NAME) { p.nth_text(1).to_ascii_lowercase() } else { Vec::new() }
}

/// One piece of content inside the elements `open`, innermost last. Returns false, having
/// consumed nothing, when the current token ends the innermost element instead.
fn content(p: &mut Parser<'_>, open: &mut Vec<Vec<u8>>, inside: bool) -> bool {
    match p.current() {
        TEXT | RAW_TEXT | CDATA | DOCTYPE => p.bump(),
        L_ANGLE => {
            let name = name_after(p);
            if inside && open.last().is_some_and(|current| closes(current, &name)) {
                return false;
            }
            element(p, open, name);
        }
        LT_SLASH => {
            let name = name_after(p);
            if inside && open.contains(&name) {
                return false;
            }
            p.error(format!("`</{}>` closes no open element", String::from_utf8_lossy(&name)));
            let error = p.start();
            end_tag(p);
            error.complete(p, SyntaxKind::ERROR);
        }
        _ => {
            p.error("unexpected text");
            let error = p.start();
            p.bump();
            error.complete(p, SyntaxKind::ERROR);
        }
    }
    true
}

fn element(p: &mut Parser<'_>, open: &mut Vec<Vec<u8>>, name: Vec<u8>) {
    let element = p.start();
    let self_closed = start_tag(p);
    let foreign = name == b"svg" || name == b"math" || open.iter().any(|o| o == b"svg" || o == b"math");
    let closed_by_slash = self_closed && (foreign || !listed(HTML_ELEMENTS, &name));
    if is_void(&name) || closed_by_slash || p.at_eof() {
        element.complete(p, ELEMENT);
        return;
    }
    if !p.enter(MAX_DEPTH) {
        // Too deep: the content follows as siblings instead of children.
        p.error("nesting is too deep");
        element.complete(p, ELEMENT);
        return;
    }
    open.push(name);
    let mine = open.len();
    while !p.at_eof() {
        if p.at(LT_SLASH) && name_after(p) == open[mine - 1] {
            end_tag(p);
            break;
        }
        if !content(p, open, true) {
            break;
        }
    }
    open.truncate(mine - 1);
    p.leave();
    element.complete(p, ELEMENT);
}

/// A start tag; returns whether it ends with `/>`.
fn start_tag(p: &mut Parser<'_>) -> bool {
    let tag = p.start();
    p.bump();
    p.expect(TAG_NAME);
    let closed = attributes(p);
    tag.complete(p, START_TAG);
    closed
}

fn end_tag(p: &mut Parser<'_>) {
    let tag = p.start();
    p.bump();
    p.expect(TAG_NAME);
    attributes(p);
    tag.complete(p, END_TAG);
}

/// Attributes up to and including `>` or `/>`; returns whether the tag ends with `/>`.
fn attributes(p: &mut Parser<'_>) -> bool {
    loop {
        match p.current() {
            ATTR_NAME => {
                let attribute = p.start();
                p.bump();
                if p.eat(EQ) {
                    p.eat(ATTR_VALUE);
                }
                attribute.complete(p, ATTRIBUTE);
            }
            SLASH => {
                p.error("unexpected `/` in a tag");
                let error = p.start();
                p.bump();
                error.complete(p, SyntaxKind::ERROR);
            }
            R_ANGLE => {
                p.bump();
                return false;
            }
            SLASH_R_ANGLE => {
                p.bump();
                return true;
            }
            _ => {
                p.error("expected `>`");
                return false;
            }
        }
    }
}
