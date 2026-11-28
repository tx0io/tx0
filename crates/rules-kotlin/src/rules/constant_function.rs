use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `fun maxRetries() = 3` is a constant written as a function. A `const val` or a property
/// says so. Overrides, open, abstract and `expect` or `actual` members are left out.
pub(crate) struct ConstantFunction(RuleInfo);

impl ConstantFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "function-only-returns-literal",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a function without parameters only returns a literal, which a constant says more simply",
        ))
    }
}

impl Default for ConstantFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            if !params(decl).is_empty()
                || decl.child(RECEIVER_TYPE).is_some()
                || decl.child(TYPE_PARAMS).is_some()
                || [OVERRIDE_KW, OPEN_KW, ABSTRACT_KW, ACTUAL_KW, EXPECT_KW, OPERATOR_KW]
                    .iter()
                    .any(|k| has_modifier(decl, *k))
                || !annotations(decl).is_empty()
                || enclosing_class(decl).is_some_and(|c| c.child_token(INTERFACE_KW).is_some())
            {
                continue;
            }
            let Some(body) = function_body(decl) else { continue };
            let value = if body.kind() == BLOCK {
                match statements(body).as_slice() {
                    [one] if one.kind() == RETURN_EXPR => one.first_child(),
                    _ => None,
                }
            } else {
                Some(body)
            };
            let Some(value) = value else { continue };
            let constant = is_literal(value, &[INT_LITERAL, FLOAT_LITERAL, CHAR_LITERAL, TRUE_KW, FALSE_KW])
                || string_value(value).is_some();
            if !constant {
                continue;
            }
            let Some(name) = decl.child(NAME) else { continue };
            cx.report(name, format!("`{}` only returns `{}`", text(name), one_line(value)))
                .note("use a constant or a property")
                .emit();
        }
    }
}
