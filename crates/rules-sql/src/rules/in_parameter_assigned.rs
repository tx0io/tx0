use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{ASSIGN_STMT, NAME_REF};

use super::info;
use crate::scope::{DeclKind, Scopes};
use crate::syntax::dialect;

/// In PL/SQL an `IN` parameter, which is what a parameter without a mode is, cannot be
/// assigned: Oracle rejects the assignment. A local copy, or the mode `IN OUT`, says what
/// was meant.
pub(crate) struct InParameterAssigned(RuleInfo);

impl InParameterAssigned {
    pub(crate) fn new() -> Self {
        Self(info(
            "in-parameter-assigned",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a PL/SQL `IN` parameter is assigned a value",
        ))
    }
}

impl Default for InParameterAssigned {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InParameterAssigned {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::PlSql {
            return;
        }
        let scopes = Scopes::of(cx);
        for assign in cx.nodes_of(ASSIGN_STMT) {
            let Some(target) = assign.first_child().filter(|t| t.kind() == NAME_REF) else { continue };
            if target.child_tokens().count() != 1 {
                continue;
            }
            let Some(token) = target.first_token() else { continue };
            let Some(decl) = scopes.resolve(token) else { continue };
            if decl.kind != DeclKind::Parameter {
                continue;
            }
            let out = decl.node.child_tokens().any(|t| t.text().eq_ignore_ascii_case(b"out"));
            if !out {
                let name = String::from_utf8_lossy(token.text()).into_owned();
                super::report(cx, assign, format!("`{name}` is an `IN` parameter and cannot be assigned"))
                    .emit();
            }
        }
    }
}
