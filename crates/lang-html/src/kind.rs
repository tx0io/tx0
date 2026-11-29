//! Token, trivia and node kinds of HTML.
//!
//! Comments and whitespace between tags are trivia. A run of character data is one `TEXT`
//! token without the whitespace around it; character references stay inside it. The
//! content of `script`, `style`, `textarea`, `title` and the other raw text elements is one
//! `RAW_TEXT` token, read up to the matching end tag as the tokenizer of the HTML standard
//! does.
//!
//! ```text
//! DOCUMENT   = { DOCTYPE | ELEMENT | TEXT | CDATA | ERROR } EOF
//! ELEMENT    = START_TAG { ELEMENT | TEXT | RAW_TEXT | CDATA | DOCTYPE | ERROR } [END_TAG]
//! START_TAG  = '<' TAG_NAME { ATTRIBUTE } ('>' | '/>')
//! ATTRIBUTE  = ATTR_NAME ['=' ATTR_VALUE]
//! END_TAG    = '</' TAG_NAME { ATTRIBUTE } '>'
//! ```
//!
//! An element without `END_TAG` was closed implicitly: it is void, such as `img`, it was
//! written with `/>` inside `svg` or `math`, its end tag may be left out, as for `li` and `p`, or
//! it was left open by mistake. An end tag that matches no open element is an `ERROR` node.

use tx0_syntax::{SyntaxKind, TokenSet};

tx0_syntax::kinds! {
    names: KIND_NAMES, descriptions: KIND_DESCRIPTIONS;

    WHITESPACE: "whitespace",
    COMMENT: "comment",

    TEXT: "text",
    RAW_TEXT: "raw text",
    DOCTYPE: "doctype",
    CDATA: "CDATA section",
    L_ANGLE: "`<`",
    LT_SLASH: "`</`",
    R_ANGLE: "`>`",
    SLASH_R_ANGLE: "`/>`",
    SLASH: "`/`",
    TAG_NAME: "tag name",
    ATTR_NAME: "attribute name",
    EQ: "`=`",
    ATTR_VALUE: "attribute value",

    DOCUMENT: "document",
    ELEMENT: "element",
    START_TAG: "start tag",
    END_TAG: "end tag",
    ATTRIBUTE: "attribute",
}

/// Tokens whose text is part of the syntax fingerprint.
pub(crate) const TEXT_KINDS: TokenSet =
    TokenSet::new(&[TEXT, RAW_TEXT, DOCTYPE, CDATA, TAG_NAME, ATTR_NAME, ATTR_VALUE, SyntaxKind::UNKNOWN]);

/// Elements that never have content or an end tag.
pub const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track",
    "wbr", "keygen", "basefont", "bgsound", "frame",
];

/// Elements whose content is read as text up to their end tag.
pub const RAW_TEXT_ELEMENTS: &[&str] =
    &["script", "style", "textarea", "title", "xmp", "iframe", "noembed", "noframes", "plaintext"];

/// Whether an element of this lowercase name is void.
#[must_use]
pub fn is_void(name: &[u8]) -> bool {
    VOID_ELEMENTS.iter().any(|v| v.as_bytes() == name)
}
