use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{BINARY_EXPR, CONDITIONAL_EXPR, DO_STMT, IF_STMT, NAME_REF, PREFIX_EXPR, WHILE_STMT};

use crate::scope::Scopes;
use crate::types::{Type, type_of};

/// A `Boolean` can be `true`, `false` or `null`. Used as the condition of an `if` or a
/// loop, or with `!`, `&&` or `||`, it is unboxed, and `null` throws. `Boolean.TRUE.equals(x)`
/// treats `null` as false.
///
/// Reported is a variable declared as `Boolean` used as a condition or as an operand of a
/// logical operator, unless the same statement compares it with `null`.
pub(crate) struct BoxedBooleanCondition(RuleInfo);

impl BoxedBooleanCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "boxed-boolean-condition",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `Boolean` object is used directly as a condition, which throws `NullPointerException` when it is null",
        ))
    }
}

impl Default for BoxedBooleanCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BoxedBooleanCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for name in cx.nodes_of(NAME_REF) {
            let Some(parent) = name.parent() else { continue };
            let kind = parent.kind();
            let condition = ((kind == IF_STMT || kind == WHILE_STMT || kind == CONDITIONAL_EXPR)
                && parent.first_child() == Some(name))
                || (kind == DO_STMT && parent.children().nth(1) == Some(name))
                || (kind == PREFIX_EXPR && crate::syntax::negates(parent))
                || (kind == BINARY_EXPR && super::metrics::logical(parent).is_some());
            if !condition || type_of(&scopes, name) != Some(Type::Class("java.lang.Boolean")) {
                continue;
            }
            let guarded = crate::syntax::enclosing(name)
                .find(|a| {
                    a.parent().is_some_and(|p| p.kind() == tx0_java::kind::BLOCK || crate::syntax::is_body(p))
                })
                .is_some_and(|stmt| {
                    let text = stmt.text();
                    let mut probe = name.text().to_vec();
                    probe.extend_from_slice(b" != null");
                    let mut other = name.text().to_vec();
                    other.extend_from_slice(b" == null");
                    text.windows(probe.len()).any(|w| w == probe.as_slice())
                        || text.windows(other.len()).any(|w| w == other.as_slice())
                });
            if !guarded {
                found.push(name);
            }
        }
        for name in found {
            cx.report(name, "this Boolean throws when it is null").emit();
        }
    }
}
