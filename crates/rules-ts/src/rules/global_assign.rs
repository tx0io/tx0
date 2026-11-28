use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{Access, Scopes};
use crate::syntax::recovered;
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{IF_STMT, NAME_REF, PREFIX_EXPR, TYPEOF_KW};

/// `undefined = 0`, `Object = MyObject`, `JSON = null`: assigning to a built-in global
/// either fails, for the read-only `undefined`, `NaN` and `Infinity`, or replaces it for
/// every other script and library in the program.
///
/// The name must refer to a well-known global that the file does not declare itself.
/// Assignments inside an `if` that tests the same name with `typeof`, as a fallback for
/// environments without it does, are left alone.
pub(crate) struct GlobalAssign(RuleInfo);

impl GlobalAssign {
    pub(crate) fn new() -> Self {
        Self(info(
            "global-assign",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a built-in global is assigned another value",
        ))
    }
}

impl Default for GlobalAssign {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GlobalAssign {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NAME_REF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for name in cx.nodes_of(NAME_REF) {
            let Some(token) = name.first_token() else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            // Most names are read; whether one is written is a single lookup.
            if !scopes.access(token).is_some_and(Access::writes) {
                continue;
            }
            let Some(global) = scopes.global(name) else { continue };
            if guarded(name, global) || recovered(name) {
                continue;
            }
            cx.report(name, format!("this assignment replaces the built-in global `{global}`")).emit();
        }
    }
}

/// Whether an assignment is inside an `if` whose condition applies `typeof` to the global.
fn guarded(name: SyntaxNode<'_>, global: &str) -> bool {
    name.ancestors().filter(|a| a.kind() == IF_STMT).any(|stmt| {
        stmt.children().next().is_some_and(|condition| {
            condition.descendants().any(|n| {
                n.kind() == PREFIX_EXPR
                    && n.first_token().is_some_and(|t| t.kind() == TYPEOF_KW)
                    && n.first_child().is_some_and(|o| o.text() == global.as_bytes())
            })
        })
    })
}
