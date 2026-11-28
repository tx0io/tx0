use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BANG_EQ, BINARY_EXPR, EQ_EQ, NAME};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{Decl, DeclKind, Scopes, Target};
use crate::syntax::{is_nil, operator, unparen};

/// `if handler != nil` where `handler` is a function declared with `func handler(...)`:
/// a declared function is never nil, so the comparison is always the same. Usually a
/// variable or field holding a function was meant, or the function was meant to be
/// called, as in `handler() != nil`.
///
/// The name must resolve to a function declared in the file, and the other operand of `==`
/// or `!=` must be the predeclared `nil`.
pub(crate) struct FunctionComparedWithNil(RuleInfo);

impl FunctionComparedWithNil {
    pub(crate) fn new() -> Self {
        Self(info(
            "function-compared-with-nil",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a declared function is compared with `nil`, which it never is",
        ))
    }
}

impl Default for FunctionComparedWithNil {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FunctionComparedWithNil {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for compare in cx.nodes_of(BINARY_EXPR) {
            let always = match operator(compare) {
                Some(k) if k == EQ_EQ => false,
                Some(k) if k == BANG_EQ => true,
                _ => continue,
            };
            let operands: Vec<_> = compare.children().map(unparen).collect();
            let [left, right] = operands.as_slice() else { continue };
            let function = if is_nil(&scopes, *right) {
                *left
            } else if is_nil(&scopes, *left) {
                *right
            } else {
                continue;
            };
            if function.kind() != NAME
                || !matches!(scopes.resolve(function), Target::Decl(Decl { kind: DeclKind::Func, .. }))
            {
                continue;
            }
            let name = String::from_utf8_lossy(function.text()).into_owned();
            cx.report(compare, format!("the function `{name}` is never nil, so this is always {always}"))
                .emit();
        }
    }
}
