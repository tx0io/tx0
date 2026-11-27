use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{BOOLEAN_KW, ELSE_KW, IF_STMT, METHOD_DECL, NAME_REF, PRIMITIVE_TYPE, PUBLIC_KW};

use crate::decl;
use crate::syntax::unparen;

/// `render(true)` does not say what `true` means; the method is two methods behind one
/// name. Two methods with names that say what each does read better at the call site.
///
/// Reported is a boolean parameter of a public method whose whole body is an `if` with
/// an `else` that tests that parameter alone.
pub(crate) struct BooleanSelectorParameter(RuleInfo);

impl BooleanSelectorParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "boolean-selector-parameter",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a public method takes a boolean only to choose between two bodies, so each call site passes a bare `true` or `false`",
        ))
    }
}

impl Default for BooleanSelectorParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BooleanSelectorParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            if !decl::has_modifier(method, PUBLIC_KW) || decl::annotated(method, "Override") {
                continue;
            }
            let Some(body) = decl::body(method) else { continue };
            let mut statements = body.children();
            let (Some(only), None) = (statements.next(), statements.next()) else { continue };
            if only.kind() != IF_STMT || only.child_token(ELSE_KW).is_none() {
                continue;
            }
            let Some(condition) = only.first_child().map(unparen) else { continue };
            let condition = if crate::syntax::negates(condition) {
                condition.first_child().map_or(condition, unparen)
            } else {
                condition
            };
            if condition.kind() != NAME_REF {
                continue;
            }
            let param = decl::parameters(method).into_iter().find(|p| {
                decl::name(*p) == Some(condition.text())
                    && p.child(PRIMITIVE_TYPE).is_some_and(|t| t.child_token(BOOLEAN_KW).is_some())
            });
            if let Some(param) = param {
                found.push(param);
            }
        }
        for param in found {
            cx.report(param, "this flag only chooses between two bodies of the method").emit();
        }
    }
}
