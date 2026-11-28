use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BLOCK, LOCAL_DECL, NAME, NAME_REF, USING_KW, USING_STMT, VAR_DECLARATOR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{BODIES, calls_named};

use super::info;

/// A `using` disposes its variable at the end of its scope. Calling `Dispose()` on it as
/// well disposes it twice; most types tolerate that, but some throw, and the explicit call
/// suggests that the variable is used after it was meant to be released. The rule reports
/// `x.Dispose()` where `x` is declared by a `using` statement or declaration around the call.
pub(crate) struct UsingVariableDisposed(RuleInfo);

impl UsingVariableDisposed {
    pub(crate) fn new() -> Self {
        Self(info(
            "using-variable-disposed",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a variable declared by `using` is also disposed by an explicit `Dispose()` call",
        ))
    }
}

impl Default for UsingVariableDisposed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UsingVariableDisposed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Dispose"]) {
            let Some(receiver) = call.receiver.filter(|r| r.kind() == NAME_REF) else { continue };
            if call.arg_count() != 0 || !declared_by_using(call.node, receiver.text()) {
                continue;
            }
            let shown = String::from_utf8_lossy(receiver.text()).into_owned();
            cx.report(call.node, format!("`{shown}` is disposed here and again by its `using`")).emit();
        }
    }
}

fn declared_by_using(at: SyntaxNode<'_>, name: &[u8]) -> bool {
    let declares = |decl: SyntaxNode<'_>| {
        decl.children()
            .filter(|d| d.kind() == VAR_DECLARATOR)
            .any(|d| d.child(NAME).is_some_and(|n| n.text() == name))
    };
    for ancestor in at.ancestors().take_while(|a| !BODIES.contains(&a.kind())) {
        if ancestor.kind() == USING_STMT && ancestor.child(LOCAL_DECL).is_some_and(declares) {
            return true;
        }
        if ancestor.kind() == BLOCK {
            let start = at.text_range().start;
            let found = ancestor
                .children()
                .take_while(|c| c.text_range().end <= start)
                .filter(|c| c.kind() == LOCAL_DECL && c.child_tokens().any(|t| t.kind() == USING_KW))
                .any(declares);
            if found {
                return true;
            }
        }
    }
    false
}
