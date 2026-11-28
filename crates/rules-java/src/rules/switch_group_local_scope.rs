use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{DECLARATOR, LOCAL_VAR_DECL, NAME, SWITCH_GROUP};

use crate::scope::Scopes;

/// A local variable declared under one `case` is in scope for the rest of the `switch`,
/// but its initializer runs only when that case is taken. A later case that uses it relies
/// on falling through, or reads a variable it must assign first.
///
/// Reported is a use, in a later group, of a local variable declared in a group of a
/// `switch` with colon labels.
pub(crate) struct SwitchGroupLocalScope(RuleInfo);

impl SwitchGroupLocalScope {
    pub(crate) fn new() -> Self {
        Self(info(
            "switch-group-local-scope",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a variable declared in one `case` group of a `switch` is used in a later group, where it may not have been assigned",
        ))
    }
}

impl Default for SwitchGroupLocalScope {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwitchGroupLocalScope {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for group in cx.nodes_of(SWITCH_GROUP) {
            let Some(block) = group.parent() else { continue };
            for local in group.children().filter(|c| c.kind() == LOCAL_VAR_DECL) {
                for declarator in local.children().filter(|d| d.kind() == DECLARATOR) {
                    let Some(name) = declarator.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token)
                    else {
                        continue;
                    };
                    let Some(var) = scopes.variables().find(|v| v.name == name) else { continue };
                    let end = group.text_range().end;
                    let later = scopes.references(var).find(|t| {
                        t.text_range().start >= end && block.text_range().contains(t.text_range().start)
                    });
                    if let Some(token) = later {
                        found.push(token.parent());
                    }
                }
            }
        }
        for node in found {
            cx.report(node, "this variable belongs to an earlier case").emit();
        }
    }
}
