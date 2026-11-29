//! Token, trivia and node kinds of YAML.
//!
//! Node shapes. Block collections are decided by the columns of their tokens, as in the
//! YAML specification; flow collections by their brackets.
//!
//! ```text
//! YAML_FILE      = {DOCUMENT} EOF
//! DOCUMENT       = {DIRECTIVE} ['---'] [Node] ['...']
//! Node           = BLOCK_MAPPING | BLOCK_SEQUENCE | FLOW_MAPPING | FLOW_SEQUENCE | SCALAR | ALIAS_NODE
//! BLOCK_MAPPING  = MAPPING_ENTRY {MAPPING_ENTRY}          entries in one column
//! MAPPING_ENTRY  = ['?'] KEY [':' VALUE]
//! KEY, VALUE     = [PROPERTIES] [Node]
//! BLOCK_SEQUENCE = SEQUENCE_ITEM {SEQUENCE_ITEM}          dashes in one column
//! SEQUENCE_ITEM  = '-' [PROPERTIES] [Node]
//! FLOW_MAPPING   = '{' [MAPPING_ENTRY {',' MAPPING_ENTRY}] [','] '}'
//! FLOW_SEQUENCE  = '[' [FlowItem {',' FlowItem}] [','] ']'  FlowItem = SEQUENCE_ITEM-like
//! SCALAR         = PLAIN {PLAIN} | SINGLE_QUOTED | DOUBLE_QUOTED | BLOCK_SCALAR
//! PROPERTIES     = (ANCHOR | TAG) {ANCHOR | TAG}
//! ```
//!
//! A plain scalar over several lines is one SCALAR node with one PLAIN token per line. A
//! block scalar (`|` or `>`) is one token with its header and all its lines.

use tx0_syntax::{SyntaxKind, TokenSet};

tx0_syntax::kinds! {
    names: KIND_NAMES, descriptions: KIND_DESCRIPTIONS;

    WHITESPACE: "whitespace",
    COMMENT: "comment",

    PLAIN: "plain scalar",
    SINGLE_QUOTED: "single-quoted scalar",
    DOUBLE_QUOTED: "double-quoted scalar",
    BLOCK_SCALAR: "block scalar",
    ANCHOR: "anchor",
    ALIAS: "alias",
    TAG: "tag",
    COLON: "`:`",
    DASH: "`-`",
    QUESTION: "`?`",
    COMMA: "`,`",
    L_BRACE: "`{`",
    R_BRACE: "`}`",
    L_BRACK: "`[`",
    R_BRACK: "`]`",
    DOC_START: "`---`",
    DOC_END: "`...`",
    DIRECTIVE: "directive",

    YAML_FILE: "YAML file",
    DOCUMENT: "document",
    BLOCK_MAPPING: "block mapping",
    MAPPING_ENTRY: "mapping entry",
    KEY: "key",
    VALUE: "value",
    BLOCK_SEQUENCE: "block sequence",
    SEQUENCE_ITEM: "sequence item",
    FLOW_MAPPING: "flow mapping",
    FLOW_SEQUENCE: "flow sequence",
    SCALAR: "scalar",
    ALIAS_NODE: "alias",
    PROPERTIES: "node properties",
}

pub(crate) const TEXT_KINDS: TokenSet = TokenSet::new(&[
    PLAIN,
    SINGLE_QUOTED,
    DOUBLE_QUOTED,
    BLOCK_SCALAR,
    ANCHOR,
    ALIAS,
    TAG,
    DIRECTIVE,
    SyntaxKind::UNKNOWN,
]);
