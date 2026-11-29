use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{ASSIGN_STMT, NAME_REF};

use super::info;
use crate::scope::{DeclKind, Scopes};

/// A PL/SQL `CONSTANT` cannot be assigned after its declaration; Oracle rejects the code
/// when it compiles the block. Reported is an assignment to a local declared `CONSTANT`.
pub(crate) struct ConstantAssigned(RuleInfo);

impl ConstantAssigned {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-assigned",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a PL/SQL constant is assigned a value",
        ))
    }
}

impl Default for ConstantAssigned {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantAssigned {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for assign in cx.nodes_of(ASSIGN_STMT) {
            let Some(target) =
                assign.first_child().filter(|t| t.kind() == NAME_REF && t.child_tokens().count() == 1)
            else {
                continue;
            };
            let Some(token) = target.first_token() else { continue };
            let Some(decl) = scopes.resolve(token) else { continue };
            let constant = decl.kind == DeclKind::Local
                && decl
                    .node
                    .child_tokens()
                    .nth(1)
                    .is_some_and(|t| t.text().eq_ignore_ascii_case(b"constant"));
            if constant {
                let name = String::from_utf8_lossy(token.text()).into_owned();
                super::report(cx, assign, format!("`{name}` is a constant and cannot be assigned")).emit();
            }
        }
    }
}
