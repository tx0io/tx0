use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BANG_EQ, BINARY_EXPR, EQ_EQ};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{called, is_nil, operator, unparen};

/// `reflect.ValueOf(a) == reflect.ValueOf(b)`: a `reflect.Value` is a struct with a type,
/// a pointer and flags, and `==` compares those, so two values holding equal data are
/// usually unequal. `Value.Equal`, `Interface()` compared with `==`, or `reflect.DeepEqual`
/// compare what the values hold.
///
/// An operand of `==` or `!=` must be a call of `reflect.ValueOf` or `reflect.Indirect`,
/// resolved through the imports of the file, and the other operand must not be `nil`.
pub(crate) struct ReflectValueEquality(RuleInfo);

impl ReflectValueEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "reflect-value-equality",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "two `reflect.Value`s are compared with `==`, which compares their internals rather than the values they hold",
        ))
    }
}

impl Default for ReflectValueEquality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReflectValueEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR]).imports(&["reflect"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"reflect") {
            return;
        }
        let scopes = Scopes::of(cx);
        for compare in cx.nodes_of(BINARY_EXPR) {
            let op = match operator(compare) {
                Some(k) if k == EQ_EQ => "==",
                Some(k) if k == BANG_EQ => "!=",
                _ => continue,
            };
            let operands: Vec<_> = compare.children().map(unparen).collect();
            let [left, right] = operands.as_slice() else { continue };
            let is_value = |e| matches!(called(&scopes, e), Some((b"reflect", b"ValueOf" | b"Indirect")));
            if !(is_value(*left) || is_value(*right)) || is_nil(&scopes, *left) || is_nil(&scopes, *right) {
                continue;
            }
            cx.report(
                compare,
                format!("`{op}` on `reflect.Value`s compares their internals, not the values they hold"),
            )
            .note("use `Value.Equal`, compare `Interface()` results, or call `reflect.DeepEqual`")
            .emit();
        }
    }
}
