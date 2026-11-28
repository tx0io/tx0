use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{FOR_STMT, FOR_UPDATE, LOCAL_DECL, NAME, NAME_REF, VAR_DECLARATOR};
use tx0_rule::{Context, Rule};

use crate::syntax::{condition, mentions, writes};

use super::info;

/// `for (int j = 0; j < n; i++)` declares and tests `j` but increments `i`; unless the body
/// changes `j`, the loop never ends or never runs. This typically comes from copying an
/// outer loop. The rule reports a `for` loop that declares one variable, tests it in the
/// condition, steps only other variables, and does not change it in its body.
pub(crate) struct LoopStepsOtherVariable(RuleInfo);

impl LoopStepsOtherVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-steps-other-variable",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `for` loop tests one variable and steps another, so its condition never changes",
        ))
    }
}

impl Default for LoopStepsOtherVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopStepsOtherVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["for"]) {
            return;
        }
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(decl) = stmt.child(LOCAL_DECL) else { continue };
            let mut declarators = decl.children().filter(|c| c.kind() == VAR_DECLARATOR);
            let (Some(declarator), None) = (declarators.next(), declarators.next()) else { continue };
            let Some(name) = declarator.child(NAME).map(tx0_syntax::SyntaxNode::text) else { continue };
            let (Some(cond), Some(update)) = (condition(stmt), stmt.child(FOR_UPDATE)) else { continue };
            if !mentions(cond, name) || writes(update, name) {
                continue;
            }
            let Some(stepped) = update
                .descendants()
                .find(|n| n.kind() == NAME_REF && writes(n.parent().unwrap_or(*n), n.text()))
            else {
                continue;
            };
            if mentions(cond, stepped.text()) {
                continue;
            }
            let body = stmt.children().last().filter(|b| b.id() != update.id());
            if body.is_some_and(|b| writes(b, name)) {
                continue;
            }
            let (tested, stepped) = (
                String::from_utf8_lossy(name).into_owned(),
                String::from_utf8_lossy(stepped.text()).into_owned(),
            );
            cx.report(update, format!("the loop tests `{tested}` but steps `{stepped}`")).emit();
        }
    }
}
