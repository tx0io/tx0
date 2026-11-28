//! Token, trivia and node kinds of XML.
//!
//! Comments and whitespace outside tags are trivia, and so is whitespace between
//! attributes. A run of character data is one `TEXT` token without the whitespace around
//! it; entity and character references stay inside it. The XML declaration and other
//! processing instructions are `PI` tokens, the document type declaration, with its
//! internal subset, is one `DOCTYPE` token.
//!
//! ```text
//! DOCUMENT   = { PI | DOCTYPE | ELEMENT | TEXT | CDATA | ERROR } EOF
//! ELEMENT    = START_TAG [{ ELEMENT | TEXT | CDATA | PI | ERROR } END_TAG]
//! START_TAG  = '<' NAME { ATTRIBUTE } ('>' | '/>')
//! ATTRIBUTE  = NAME '=' STRING
//! END_TAG    = '</' NAME '>'
//! ```
//!
//! An element whose start tag ends with `/>` is empty and has no content or end tag.

use tx0_syntax::{SyntaxKind, TokenSet};

tx0_syntax::kinds! {
    names: KIND_NAMES, descriptions: KIND_DESCRIPTIONS;

    WHITESPACE: "whitespace",
    COMMENT: "comment",

    TEXT: "text",
    CDATA: "CDATA section",
    PI: "processing instruction",
    DOCTYPE: "document type declaration",
    L_ANGLE: "`<`",
    LT_SLASH: "`</`",
    R_ANGLE: "`>`",
    SLASH_R_ANGLE: "`/>`",
    NAME: "name",
    EQ: "`=`",
    STRING: "quoted value",

    DOCUMENT: "document",
    ELEMENT: "element",
    START_TAG: "start tag",
    END_TAG: "end tag",
    ATTRIBUTE: "attribute",
}

/// Tokens whose text is part of the syntax fingerprint.
pub(crate) const TEXT_KINDS: TokenSet =
    TokenSet::new(&[TEXT, CDATA, PI, DOCTYPE, NAME, STRING, SyntaxKind::UNKNOWN]);
