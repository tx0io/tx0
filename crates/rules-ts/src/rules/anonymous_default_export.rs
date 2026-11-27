use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARROW_FUNCTION, CLASS_DECL, CLASS_EXPR, DEFAULT_KW, EXPORT_ASSIGNMENT, EXPORT_KW, FUNCTION_DECL,
    FUNCTION_EXPR, NAME,
};

use super::{info, shape};
use crate::syntax::unparen;

/// A default export without a name gets whatever name each importer picks, so the same
/// thing appears under different names across a code base, stack traces and dev tools show
/// it as anonymous, and searching for it finds nothing.
///
/// Reported are `export default function () {}`, `export default class {}` and default
/// exports of arrow functions and unnamed function or class expressions.
pub(crate) struct AnonymousDefaultExport(RuleInfo);

impl AnonymousDefaultExport {
    pub(crate) fn new() -> Self {
        Self(info(
            "anonymous-default-export",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the default export is a function or class without a name",
        ))
    }
}

impl Default for AnonymousDefaultExport {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AnonymousDefaultExport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let declarations: Vec<_> = cx.nodes_of(FUNCTION_DECL).chain(cx.nodes_of(CLASS_DECL)).collect();
        for decl in declarations {
            if decl.child_token(EXPORT_KW).is_some()
                && decl.child_token(DEFAULT_KW).is_some()
                && decl.child(NAME).is_none()
            {
                report(cx, decl);
            }
        }
        for export in cx.nodes_of(EXPORT_ASSIGNMENT) {
            if export.child_token(DEFAULT_KW).is_none() {
                continue;
            }
            let Some(value) = export.first_child().map(unparen) else { continue };
            let unnamed = value.kind() == ARROW_FUNCTION
                || ((value.kind() == FUNCTION_EXPR || value.kind() == CLASS_EXPR)
                    && value.child(NAME).is_none());
            if unnamed {
                report(cx, value);
            }
        }
    }
}

fn report(cx: &mut Context<'_>, node: SyntaxNode<'_>) {
    let Some(head) = shape::head(node).or_else(|| node.first_token()) else { return };
    cx.report_span(shape::span_of(head), crate::symbol(node), "this default export has no name").emit();
}
