use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARRAY_ACCESS, ASSIGN_EXPR, FIELD_ACCESS, NAME_REF, VOLATILE_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{may_vary, one_line, operation, recovered, same_tokens, unparen};

/// `x = x`, `this.size = this.size`, `a[i] = a[i]`: assigning something to itself does
/// nothing, and usually stands for an assignment to something else.
///
/// The common case is a constructor or setter whose parameter is named differently from
/// the field, as `this.name = name` without a parameter `name`: the name then refers to the
/// field. That is reported only when the field is declared in the class of `this` and
/// nothing closer declares the name, so that the name certainly is the field and not an
/// inherited one or a parameter.
///
/// Targets that call methods or create objects on the way, as `next().value =
/// next().value`, may name different variables on each side and are left alone, and so are
/// volatile fields, whose writes are seen by other threads and can be the point.
pub(crate) struct SelfAssignment(RuleInfo);

impl SelfAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-assignment",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a variable is assigned to itself",
        ))
    }
}

impl Default for SelfAssignment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelfAssignment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "=" {
                continue;
            }
            let (target, value) = (unparen(op.left), unparen(op.right));
            let same = same_tokens(target, value)
                && [NAME_REF, FIELD_ACCESS, ARRAY_ACCESS].contains(&target.kind())
                && !may_vary(target);
            // `this.name = name`, where `name` is the field.
            let field = !same
                && target.kind() == FIELD_ACCESS
                && value.kind() == NAME_REF
                && scopes.this_field(target).is_some_and(|f| scopes.variable_of(value) == Some(f));
            if !(same || field) || recovered(expr) {
                continue;
            }
            let variable = scopes.variable_of(target);
            if variable.is_some_and(|v| v.has_modifier(VOLATILE_KW)) {
                continue;
            }
            let text = one_line(cx, target);
            let note = if field {
                let name = one_line(cx, value);
                format!("`{name}` is the field here, since no parameter or local variable has that name")
            } else {
                "an assignment of a variable to itself has no effect".to_owned()
            };
            cx.report(expr, format!("`{text}` is assigned to itself")).note(note).emit();
        }
    }
}
