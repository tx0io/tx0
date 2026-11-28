use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARG_LIST, ARROW_FUNCTION, CALL_EXPR, NAME, NAME_REF, PARAM, PARAM_LIST};

use super::info;
use crate::syntax::{arguments, callee, unparen};

/// `values.map((v) => Number(v))` wraps a function that takes one argument in another that
/// does nothing more; `values.map(Number)` passes it directly.
///
/// Reported are arrow functions with one parameter whose body only calls `Number`,
/// `String`, `Boolean` or `BigInt` with that parameter, given as an argument.
pub(crate) struct ConversionWrappedInArrow(RuleInfo);

impl ConversionWrappedInArrow {
    pub(crate) fn new() -> Self {
        Self(info(
            "conversion-wrapped-in-arrow",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an arrow function only passes its parameter to `Number`, `String` or `Boolean`, which can be passed directly",
        ))
    }
}

impl Default for ConversionWrappedInArrow {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConversionWrappedInArrow {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("=>") {
            return;
        }
        for arrow in cx.nodes_of(ARROW_FUNCTION) {
            if arrow.parent().is_none_or(|p| p.kind() != ARG_LIST) {
                continue;
            }
            let params: Vec<_> = arrow.child(PARAM_LIST).map_or_else(
                || arrow.children().filter(|c| c.kind() == NAME).collect(),
                |l| l.children().filter(|p| p.kind() == PARAM).collect(),
            );
            let [param] = params.as_slice() else { continue };
            let Some(name) = (if param.kind() == NAME { Some(*param) } else { param.child(NAME) })
                .map(tx0_syntax::SyntaxNode::text)
            else {
                continue;
            };
            if param.kind() == PARAM && param.child(tx0_ts::kind::TYPE_ANNOTATION).is_some() {
                continue;
            }
            let Some(body) = arrow.children().last().map(unparen).filter(|b| b.kind() == CALL_EXPR) else {
                continue;
            };
            let Some(function) =
                callee(body).filter(|c| matches!(c.text(), b"Number" | b"String" | b"Boolean" | b"BigInt"))
            else {
                continue;
            };
            let args = arguments(body);
            if matches!(args.as_slice(), [a] if unparen(*a).kind() == NAME_REF && a.text() == name) {
                cx.report(
                    arrow,
                    format!(
                        "this arrow only calls `{}`, which can be passed directly",
                        String::from_utf8_lossy(function.text())
                    ),
                )
                .emit();
            }
        }
    }
}
