//! Inline scripts: the content of `script` elements, parsed with the JavaScript parser of
//! `tx0-ts` so that rules can look at the code a page runs.

use std::rc::Rc;

use tx0_html::kind::RAW_TEXT;
use tx0_rule::Context;
use tx0_syntax::SyntaxTree;

use crate::doc::{Doc, El, has_template_code};

/// What a `script` element holds, by its `type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScriptKind {
    Classic,
    Module,
    Json,
    /// Data for some other consumer, such as a template or a shader.
    Other,
}

/// The kind of script an element holds.
pub(crate) fn kind_of(element: &El) -> Option<ScriptKind> {
    if element.unknown("type") {
        return None;
    }
    let kind = match element.lower("type").as_deref() {
        None
        | Some(
            ""
            | "text/javascript"
            | "application/javascript"
            | "text/ecmascript"
            | "application/ecmascript"
            | "application/x-javascript"
            | "text/x-javascript",
        ) => ScriptKind::Classic,
        Some("module") => ScriptKind::Module,
        Some("application/json" | "application/ld+json" | "importmap" | "speculationrules") => {
            ScriptKind::Json
        }
        Some(_) => ScriptKind::Other,
    };
    Some(kind)
}

/// An inline script with its code and its tree.
#[derive(Debug)]
pub(crate) struct Script {
    /// Index of the `script` element in [`Doc::elements`].
    pub(crate) element: usize,
    /// Byte offset of the code in the file.
    pub(crate) offset: u32,
    pub(crate) code: String,
    pub(crate) kind: ScriptKind,
    /// The JavaScript tree, for classic scripts and modules.
    pub(crate) tree: Option<SyntaxTree>,
}

/// The inline scripts of the file that hold code as written: no `src`, no template code,
/// no legacy `<!--` hiding, which the JavaScript grammar of a module rejects.
#[derive(Debug, Default)]
pub(crate) struct Scripts(pub(crate) Vec<Script>);

impl Scripts {
    pub(crate) fn of(cx: &Context<'_>) -> Rc<Scripts> {
        let doc = Doc::of(cx);
        cx.shared(|_| {
            let mut scripts = Vec::new();
            for (index, element) in doc.named("script") {
                if element.bound("src") || element.templated {
                    continue;
                }
                let Some(kind) = kind_of(element) else { continue };
                let Some(token) = doc.node(element).child_tokens().find(|t| t.kind() == RAW_TEXT) else {
                    continue;
                };
                let Ok(code) = std::str::from_utf8(token.text()) else { continue };
                if code.trim().is_empty()
                    || has_template_code(code)
                    || code.contains("<!--")
                    || code.contains("-->")
                {
                    continue;
                }
                let tree = matches!(kind, ScriptKind::Classic | ScriptKind::Module)
                    .then(|| tx0_ts::parse(code.as_bytes(), tx0_ts::Dialect::JAVASCRIPT));
                scripts.push(Script {
                    element: index,
                    offset: token.text_range().start,
                    code: code.to_owned(),
                    kind,
                    tree,
                });
            }
            Scripts(scripts)
        })
    }
}
