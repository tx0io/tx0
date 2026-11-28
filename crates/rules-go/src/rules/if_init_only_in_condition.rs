use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{EXPR_LIST, IF_STMT, NAME, SHORT_VAR_DECL};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{If, error_like};

/// `if n := len(items); n > 10 {` where `n` is used nowhere else: the variable only
/// renames the expression for one comparison, so the reader has to follow the name to
/// learn what is tested. `if len(items) > 10 {` says it directly.
///
/// Reported is the variable of an `if` statement's short declaration of one variable from
/// one expression, when the variable is read exactly once, in the condition, and nowhere
/// in the branches. Error variables, for which `if err := f(); err != nil` is the common
/// form, are left alone.
pub(crate) struct IfInitOnlyInCondition(RuleInfo);

impl IfInitOnlyInCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "if-init-only-in-condition",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the init statement of an `if` names a value that only its condition reads",
        ))
    }
}

impl Default for IfInitOnlyInCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IfInitOnlyInCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(IF_STMT) {
            let Some(parts) = If::of(stmt) else { continue };
            let Some(init) = parts.init.filter(|i| i.kind() == SHORT_VAR_DECL) else { continue };
            let lists: Vec<_> = init.children().filter(|n| n.kind() == EXPR_LIST).collect();
            let [targets, values] = lists.as_slice() else { continue };
            let (Some(name), 1, 1) =
                (targets.first_child(), targets.children().count(), values.children().count())
            else {
                continue;
            };
            if name.kind() != NAME || name.text() == b"_" || error_like(name.text()) {
                continue;
            }
            let declared = scopes.resolve(name);
            if !matches!(declared, Target::Decl(_)) {
                continue;
            }
            let uses: Vec<_> = stmt
                .descendants()
                .filter(|n| {
                    n.kind() == NAME
                        && *n != name
                        && n.text() == name.text()
                        && scopes.resolve(*n) == declared
                })
                .collect();
            let [only] = uses.as_slice() else { continue };
            if !crate::syntax::inside(*only, parts.condition) {
                continue;
            }
            let shown = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(name, format!("`{shown}` is used only in the condition"))
                .note("write the expression in the condition instead")
                .emit();
        }
    }
}
