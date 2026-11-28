use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_java::kind::{CLASS_LITERAL, TYPE_ARGS};
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;
use super::support::calls_named;
use crate::syntax::unparen;

/// `String.class.isInstance(value)` is `value instanceof String` written through
/// reflection: longer, and without the compiler's check that the test can ever be true. The
/// fix writes `instanceof`.
///
/// Classes with type arguments, and arrays of them, are left alone, since `instanceof` does
/// not accept every such type.
pub(crate) struct ClassLiteralIsInstance(RuleInfo);

impl ClassLiteralIsInstance {
    pub(crate) fn new() -> Self {
        Self(info(
            "class-literal-is-instance",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`isInstance` is called on a class literal instead of using `instanceof`",
        ))
    }
}

impl Default for ClassLiteralIsInstance {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClassLiteralIsInstance {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["isInstance"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["isInstance"]) {
            let Some(literal) = call.receiver.map(unparen).filter(|r| r.kind() == CLASS_LITERAL) else {
                continue;
            };
            let Some(ty) = literal.first_child() else { continue };
            if ty.descendants().any(|d| d.kind() == TYPE_ARGS) || call.arg_count() != 1 {
                continue;
            }
            let Some(value) = call.arguments().next() else { continue };
            found.push((node, ty, value));
        }
        for (node, ty, value) in found {
            let class = cx.text_of(ty).to_owned();
            let operand = cx.text_of(value).to_owned();
            let parenthesized = if [
                tx0_java::kind::NAME_REF,
                tx0_java::kind::FIELD_ACCESS,
                tx0_java::kind::METHOD_CALL,
                tx0_java::kind::THIS_EXPR,
            ]
            .contains(&unparen(value).kind())
            {
                operand
            } else {
                format!("({operand})")
            };
            let needs_parens = node.parent().is_some_and(|p| {
                p.kind() != tx0_java::kind::ARG_LIST
                    && p.kind() != tx0_java::kind::PAREN_EXPR
                    && p.kind() != tx0_java::kind::EXPR_STMT
                    && p.kind() != tx0_java::kind::RETURN_STMT
                    && p.kind() != tx0_java::kind::DECLARATOR
                    && p.kind() != tx0_java::kind::IF_STMT
            });
            let replacement = if needs_parens {
                format!("({parenthesized} instanceof {class})")
            } else {
                format!("{parenthesized} instanceof {class}")
            };
            cx.report(node, format!("`{class}.class.isInstance(...)` can be written with `instanceof`"))
                .fix(Applicability::Safe, "use `instanceof`", vec![replace(node, replacement)])
                .emit();
        }
    }
}
