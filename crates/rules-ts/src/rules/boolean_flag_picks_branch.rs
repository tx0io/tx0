use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, IF_STMT, NAME, PARAM, PARAM_LIST, TYPE_ANNOTATION};

use super::info;
use crate::scope::{Access, Scopes, Target};

/// A function whose boolean parameter picks one of two branches does two jobs, and calls
/// such as `render(true)` do not say which. Two functions, or an options object with a
/// named property, read better at the call.
///
/// Reported are parameters annotated `boolean` that are used only as the condition of an
/// `if` with an `else` branch that makes up the whole body.
pub(crate) struct BooleanFlagPicksBranch(RuleInfo);

impl BooleanFlagPicksBranch {
    pub(crate) fn new() -> Self {
        Self(info(
            "boolean-flag-picks-branch",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a boolean parameter only selects which of two things a function does",
        ))
    }
}

impl Default for BooleanFlagPicksBranch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BooleanFlagPicksBranch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(": boolean") {
            return;
        }
        let mut scopes = None;
        for list in cx.nodes_of(PARAM_LIST) {
            let Some(function) = list.parent() else { continue };
            let Some(body) = function.child(BLOCK) else { continue };
            let statements: Vec<_> = body.children().collect();
            let [only] = statements.as_slice() else { continue };
            if only.kind() != IF_STMT || only.children().count() < 3 {
                continue;
            }
            for param in list.children().filter(|p| p.kind() == PARAM) {
                let boolean = param
                    .child(TYPE_ANNOTATION)
                    .and_then(tx0_syntax::SyntaxNode::first_child)
                    .is_some_and(|t| crate::syntax::simple_type_name(t) == Some("boolean"));
                let Some(name) = param.child(NAME).filter(|_| boolean) else { continue };
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                let Target::Variable(var) = scopes.resolve(name) else { continue };
                let uses: Vec<_> =
                    scopes.references(var).filter(|r| r.access != Access::Declaration).collect();
                let condition = only.first_child();
                if let ([use_], Some(condition)) = (uses.as_slice(), condition)
                    && use_.token.parent() == condition
                {
                    cx.report(
                        param,
                        format!(
                            "`{}` only selects one of two branches",
                            String::from_utf8_lossy(name.text())
                        ),
                    )
                    .emit();
                }
            }
        }
    }
}
