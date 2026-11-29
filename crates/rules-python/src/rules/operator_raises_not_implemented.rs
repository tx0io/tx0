use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, CLASS_DEF, FUNCTION_DEF, LAMBDA_EXPR, RAISE_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::defs::{class_of, name};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `def __eq__(self, other): raise NotImplementedError`: Python asks the other operand
/// when a comparison or arithmetic method returns `NotImplemented`, and only raises
/// `TypeError` if neither side can handle the operation. Raising `NotImplementedError`
/// instead skips the other operand, and makes `==` with an unrelated object fail where it
/// should be `False`. Abstract methods, and other methods with decorators, are left
/// alone.
pub(crate) struct OperatorRaisesNotImplemented(RuleInfo);

impl OperatorRaisesNotImplemented {
    pub(crate) fn new() -> Self {
        Self(info(
            "operator-raises-not-implemented",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an operator method raises `NotImplementedError` where returning `NotImplemented` lets the other operand try",
        ))
    }
}

impl Default for OperatorRaisesNotImplemented {
    fn default() -> Self {
        Self::new()
    }
}

const OPERATORS: &[&str] = &[
    "eq",
    "ne",
    "lt",
    "le",
    "gt",
    "ge",
    "add",
    "sub",
    "mul",
    "matmul",
    "truediv",
    "floordiv",
    "mod",
    "divmod",
    "pow",
    "lshift",
    "rshift",
    "and",
    "xor",
    "or",
    "radd",
    "rsub",
    "rmul",
    "rmatmul",
    "rtruediv",
    "rfloordiv",
    "rmod",
    "rdivmod",
    "rpow",
    "rlshift",
    "rrshift",
    "rand",
    "rxor",
    "ror",
];

impl Rule for OperatorRaisesNotImplemented {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[RAISE_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(RAISE_STMT) {
            let Some(raised) = stmt.first_child().map(unparen) else { continue };
            let class = if raised.kind() == CALL_EXPR { raised.first_child() } else { Some(raised) };
            let Some(class) = class.filter(|c| c.text() == b"NotImplementedError") else { continue };
            let Some(def) =
                stmt.ancestors().find(|a| [FUNCTION_DEF, CLASS_DEF, LAMBDA_EXPR].contains(&a.kind()))
            else {
                continue;
            };
            let Some(method) = name(def).and_then(|n| std::str::from_utf8(n).ok()) else { continue };
            let operator = method.strip_prefix("__").and_then(|m| m.strip_suffix("__"));
            if !operator.is_some_and(|o| OPERATORS.contains(&o))
                || class_of(def).is_none()
                || crate::defs::decorators(def).next().is_some()
            {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if scopes.builtin(class) != Some("NotImplementedError") {
                continue;
            }
            cx.report(stmt, format!("`{method}` raises `NotImplementedError`; returning `NotImplemented` lets the other operand try"))
                .emit();
        }
    }
}
