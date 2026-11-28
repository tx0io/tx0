use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{Scopes, VarKind};
use crate::syntax::*;

/// Strings are immutable: `text += part` makes a new string with all of `text` copied, so
/// building a string this way in a loop takes time quadratic in its length. `buildString`
/// or a `StringBuilder` appends in place. Reported for local `var`s declared as `String` or
/// initialized with a string literal.
pub(crate) struct StringConcatInLoop(RuleInfo);

impl StringConcatInLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-grown-in-loop",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a string variable is extended with `+=` inside a loop, which copies the whole string each time",
        ))
    }
}

impl Default for StringConcatInLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringConcatInLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for node in cx.nodes_of(ASSIGNMENT) {
            if operator(node).is_none_or(|op| op.kind() != PLUS_EQ) {
                continue;
            }
            let Some(target) = node.first_child() else { continue };
            if target.kind() != NAME_REF {
                continue;
            }
            let Some(var) = scopes.var_of(target) else { continue };
            if var.kind != VarKind::Local || !var.mutable {
                continue;
            }
            let decl = scopes.node(var.decl);
            let string = declared_type(decl).and_then(type_name) == Some("String")
                || initializer(decl).is_some_and(|v| unparen(v).kind() == STRING_TEMPLATE);
            if !string {
                continue;
            }
            // The loop has to be inside the variable's scope, between the declaration and here.
            let in_loop =
                node.ancestors().take_while(|a| a.text_range().start > decl.text_range().start).any(|a| {
                    matches!(a.kind(), FOR_STMT | WHILE_STMT | DO_WHILE_STMT)
                        || a.kind() == LAMBDA_EXPR
                            && call_of_lambda(a).is_some_and(|c| {
                                matches!(c.name(), Some("forEach" | "forEachIndexed" | "repeat"))
                            })
                });
            if !in_loop {
                continue;
            }
            cx.report(node, format!("`{}` is copied in full on every pass of the loop", text(target)))
                .note("build the string with `buildString` or a `StringBuilder`")
                .emit();
        }
    }
}
