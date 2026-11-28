use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{BINARY_EXPR, MEMBER_EXPR, NAME_REF, PREFIX_EXPR, TYPEOF_KW};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{Constant, constant, operation, unparen};

/// `typeof x === "undefined"` guards against reading a variable that may not exist at all,
/// which is only possible for globals. For a variable declared in the file, or a property
/// access, `x === undefined` asks the same and reads plainly.
///
/// Reported are comparisons of `typeof` with `"undefined"` when the operand is a variable
/// declared in the file, or a member access that starts from one. Undeclared names, for
/// which `typeof` is the only safe test, are left alone.
pub(crate) struct TypeofOnDeclaredName(RuleInfo);

impl TypeofOnDeclaredName {
    pub(crate) fn new() -> Self {
        Self(info(
            "typeof-on-declared-name",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`typeof` tests a declared variable or a property against `\"undefined\"`",
        ))
    }
}

impl Default for TypeofOnDeclaredName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypeofOnDeclaredName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for comparison in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(comparison) else { continue };
            if !matches!(op.operator, "===" | "!==" | "==" | "!=") {
                continue;
            }
            let undefined = Some(Constant::String("undefined".into()));
            let typeof_side = if constant(op.right) == undefined {
                unparen(op.left)
            } else if constant(op.left) == undefined {
                unparen(op.right)
            } else {
                continue;
            };
            if typeof_side.kind() != PREFIX_EXPR
                || typeof_side.first_token().is_none_or(|t| t.kind() != TYPEOF_KW)
            {
                continue;
            }
            let Some(operand) = typeof_side.first_child().map(unparen) else { continue };
            // A member access is safe when the object it starts from is declared.
            let mut root = operand;
            while root.kind() == MEMBER_EXPR {
                let Some(object) = root.first_child() else { break };
                root = unparen(object);
            }
            let declared = root.kind() == NAME_REF && matches!(scopes.resolve(root), Target::Variable(_));
            if declared {
                cx.report(comparison, "this operand always exists; compare it with `undefined` directly")
                    .emit();
            }
        }
    }
}
