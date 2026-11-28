use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ARG_LIST, ASSIGN_STMT, ATTRIBUTE_EXPR, CALL_EXPR, IDENT, NAME, STRING_LIT};
use tx0_rule::{Context, Rule, Triggers};

use crate::syntax::string_value;

use super::info;

/// `T = TypeVar("U")` makes a type variable that calls itself `U` in error messages and in
/// `repr`, while the code calls it `T`; type checkers reject the assignment. The string has
/// to repeat the variable's name, as it does for `ParamSpec`, `TypeVarTuple` and `NewType`.
pub(crate) struct TypeVariableNameMismatch(RuleInfo);

impl TypeVariableNameMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "type-variable-name-mismatch",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `TypeVar`, `ParamSpec`, `TypeVarTuple` or `NewType` is given a name that differs from the variable it is assigned to",
        ))
    }
}

impl Default for TypeVariableNameMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypeVariableNameMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            let parts: Vec<_> = stmt.children().collect();
            let [target, call] = parts.as_slice() else { continue };
            if target.kind() != NAME || call.kind() != CALL_EXPR {
                continue;
            }
            let Some(callee) = call.first_child() else { continue };
            let function = match callee.kind() {
                k if k == NAME => callee.text(),
                k if k == ATTRIBUTE_EXPR => callee.child_token(IDENT).map_or(&b""[..], |t| t.text()),
                _ => continue,
            };
            if !matches!(function, b"TypeVar" | b"ParamSpec" | b"TypeVarTuple" | b"NewType") {
                continue;
            }
            let Some(first) = call.child(ARG_LIST).and_then(tx0_syntax::SyntaxNode::first_child) else {
                continue;
            };
            if first.kind() != STRING_LIT {
                continue;
            }
            let Some(value) = string_value(first) else { continue };
            if value.bytes || value.value == target.text() {
                continue;
            }
            let given = String::from_utf8_lossy(&value.value).into_owned();
            let name = String::from_utf8_lossy(target.text()).into_owned();
            let kind = String::from_utf8_lossy(function).into_owned();
            cx.report(first, format!("the {kind} assigned to `{name}` is named `{given}`")).emit();
        }
    }
}
