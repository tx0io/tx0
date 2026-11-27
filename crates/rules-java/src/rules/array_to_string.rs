use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BINARY_EXPR, METHOD_CALL};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, one_line, operation, recovered, unparen};
use crate::types::{STRING, Type, type_of};

/// `"values: " + values` with an array, or `values.toString()`, gives something like
/// `[I@1b6d3586`, the array's type and identity hash code, not its elements; so does
/// `values.hashCode()`, which differs between equal arrays. `Arrays.toString` and
/// `Arrays.hashCode` look at the elements.
///
/// Only operands whose declared type is an array are reported. A `char[]` printed with
/// `println` or passed to `String.valueOf` shows its characters, but not in a
/// concatenation, which is reported too.
pub(crate) struct ArrayToString(RuleInfo);

impl ArrayToString {
    pub(crate) fn new() -> Self {
        Self(info(
            "array-to-string",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an array is turned into a string or hash code by identity",
        ))
    }
}

impl Default for ArrayToString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArrayToString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let scopes = Scopes::of(cx);
        for expr in tree.root().descendants() {
            let array = if expr.kind() == METHOD_CALL {
                let Some(call) = Call::of(expr) else { continue };
                let method = call.named("toString") || call.named("hashCode");
                match call.receiver {
                    Some(r)
                        if method && call.arg_count() == 0 && type_of(&scopes, r) == Some(Type::Array) =>
                    {
                        r
                    }
                    _ => continue,
                }
            } else if expr.kind() == BINARY_EXPR {
                let Some(op) = operation(expr) else { continue };
                if op.operator != "+" || type_of(&scopes, expr) != Some(STRING) {
                    continue;
                }
                let (left, right) = (unparen(op.left), unparen(op.right));
                if type_of(&scopes, left) == Some(Type::Array) {
                    left
                } else if type_of(&scopes, right) == Some(Type::Array) {
                    right
                } else {
                    continue;
                }
            } else {
                continue;
            };
            if recovered(expr) {
                continue;
            }
            let text = one_line(cx, array);
            cx.report(
                array,
                format!("`{text}` is an array, which turns into its type and identity, not its elements"),
            )
            .note("`Arrays.toString` and `Arrays.hashCode` use the elements")
            .emit();
        }
    }
}
