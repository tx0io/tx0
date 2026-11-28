//! A property that takes keywords set to a word it does not take, such as
//! `display: flexbox`, `position: fix` or `vertical-align: center`. The declaration is
//! dropped.

use tx0_css::kind::{DECLARATION, IDENT};
use tx0_rule::Context;

use crate::syntax::{Decl, dialect};

declare!(
    InvalidKeywordValue,
    "invalid-keyword-value",
    Recommended,
    ["bug"],
    "a property is set to a keyword it does not accept"
);

const GLOBAL: &[&str] = &["inherit", "initial", "unset", "revert", "revert-layer"];

const KEYWORDS: &[(&str, &[&str])] = &[
    (
        "display",
        &[
            "block",
            "inline",
            "inline-block",
            "flex",
            "inline-flex",
            "grid",
            "inline-grid",
            "flow-root",
            "none",
            "contents",
            "table",
            "table-row",
            "table-cell",
            "table-column",
            "table-column-group",
            "table-header-group",
            "table-footer-group",
            "table-row-group",
            "table-caption",
            "inline-table",
            "list-item",
            "run-in",
            "ruby",
            "ruby-base",
            "ruby-text",
            "ruby-base-container",
            "ruby-text-container",
            "math",
            "-webkit-box",
            "-webkit-inline-box",
            "-ms-flexbox",
            "-ms-inline-flexbox",
            "-webkit-flex",
            "-webkit-inline-flex",
            "-moz-box",
            "-ms-grid",
            "-moz-inline-stack",
            "flow",
            "inline-list-item",
            "subgrid",
            "masonry",
            "block-flex",
            "block-grid",
        ],
    ),
    ("position", &["static", "relative", "absolute", "fixed", "sticky", "-webkit-sticky"]),
    ("float", &["left", "right", "none", "inline-start", "inline-end"]),
    ("clear", &["left", "right", "both", "none", "inline-start", "inline-end"]),
    ("visibility", &["visible", "hidden", "collapse"]),
    ("box-sizing", &["content-box", "border-box", "padding-box"]),
    (
        "text-align",
        &[
            "left",
            "right",
            "center",
            "justify",
            "start",
            "end",
            "match-parent",
            "justify-all",
            "-webkit-center",
            "-moz-center",
            "-webkit-left",
            "-webkit-right",
            "-moz-left",
            "-moz-right",
            "-khtml-center",
            "auto",
        ],
    ),
    ("vertical-align", &["baseline", "sub", "super", "text-top", "text-bottom", "middle", "top", "bottom"]),
    (
        "text-transform",
        &["none", "capitalize", "uppercase", "lowercase", "full-width", "full-size-kana", "math-auto"],
    ),
    ("font-style", &["normal", "italic", "oblique"]),
    (
        "white-space",
        &[
            "normal",
            "nowrap",
            "pre",
            "pre-wrap",
            "pre-line",
            "break-spaces",
            "-moz-pre-wrap",
            "-pre-wrap",
            "-o-pre-wrap",
        ],
    ),
    ("overflow", &["visible", "hidden", "clip", "scroll", "auto", "overlay", "-moz-hidden-unscrollable"]),
    ("overflow-x", &["visible", "hidden", "clip", "scroll", "auto", "overlay"]),
    ("overflow-y", &["visible", "hidden", "clip", "scroll", "auto", "overlay"]),
    ("flex-direction", &["row", "row-reverse", "column", "column-reverse"]),
    ("flex-wrap", &["nowrap", "wrap", "wrap-reverse"]),
    ("border-collapse", &["collapse", "separate"]),
    ("table-layout", &["auto", "fixed"]),
    ("list-style-position", &["inside", "outside"]),
    ("resize", &["none", "both", "horizontal", "vertical", "block", "inline"]),
    (
        "pointer-events",
        &[
            "auto",
            "none",
            "visiblepainted",
            "visiblefill",
            "visiblestroke",
            "visible",
            "painted",
            "fill",
            "stroke",
            "all",
            "bounding-box",
        ],
    ),
    ("user-select", &["auto", "text", "none", "contain", "all", "element"]),
    ("text-overflow", &["clip", "ellipsis"]),
    ("word-break", &["normal", "break-all", "keep-all", "break-word", "auto-phrase"]),
    ("direction", &["ltr", "rtl"]),
    ("background-attachment", &["scroll", "fixed", "local"]),
    ("background-repeat", &["repeat", "repeat-x", "repeat-y", "no-repeat", "space", "round"]),
    ("object-fit", &["fill", "contain", "cover", "none", "scale-down"]),
    ("isolation", &["auto", "isolate"]),
    ("backface-visibility", &["visible", "hidden"]),
];

fn check(cx: &mut Context<'_>) {
    let dialect = dialect(cx);
    let decls: Vec<_> = cx.nodes_of(DECLARATION).filter_map(Decl::of).collect();
    for decl in decls {
        let name = decl.name();
        let Some((_, allowed)) = KEYWORDS.iter().find(|(p, _)| *p == name) else { continue };
        if decl.dynamic(dialect) {
            continue;
        }
        let parts = decl.parts();
        let [part] = parts.as_slice() else { continue };
        let Some(token) = part.into_token().filter(|t| t.kind() == IDENT) else { continue };
        let word = String::from_utf8_lossy(token.text()).to_ascii_lowercase();
        if allowed.contains(&word.as_str()) || GLOBAL.contains(&word.as_str()) || word.starts_with("--") {
            continue;
        }
        let range = token.text_range();
        cx.report_span(
            tx0_diagnostics::Span::new(range.start, range.end),
            crate::symbol(decl.node),
            format!("`{name}` does not take `{word}`"),
        )
        .emit();
    }
}
