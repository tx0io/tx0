use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `Array<Int>` stores each element as a separate `Integer` object; `IntArray` stores the
/// numbers themselves, with less memory and no boxing on access. Likewise for the other
/// primitive types.
pub(crate) struct BoxedArray(RuleInfo);

impl BoxedArray {
    pub(crate) fn new() -> Self {
        Self(info(
            "array-of-boxed-primitives",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "an `Array<Int>` or similar holds boxed numbers where a primitive array would not",
        ))
    }
}

impl Default for BoxedArray {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BoxedArray {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(USER_TYPE) {
            if node.first_token().is_none_or(|t| t.text() != b"Array")
                || node.child_tokens().filter(|t| t.kind() == DOT).count() > 0
            {
                continue;
            }
            let Some(args) = node.child(TYPE_ARGS) else { continue };
            let projections: Vec<_> = args.children().filter(|c| c.kind() == TYPE_PROJECTION).collect();
            let [only] = projections.as_slice() else { continue };
            if only.first_token().is_some_and(|t| matches!(t.kind(), IN_KW | OUT_KW | STAR)) {
                continue;
            }
            let Some(element) = only.first_child().filter(|c| c.kind() == USER_TYPE) else { continue };
            let primitive = text(element);
            if !matches!(
                primitive,
                "Int" | "Long" | "Short" | "Byte" | "Char" | "Float" | "Double" | "Boolean"
            ) {
                continue;
            }
            cx.report(node, format!("`Array<{primitive}>` boxes every element"))
                .note(format!("use `{primitive}Array`"))
                .emit();
        }
    }
}
