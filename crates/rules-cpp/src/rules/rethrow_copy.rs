use tx0_cpp::kind::{CATCH_CLAUSE, THROW_EXPR};
use tx0_diagnostics::{Applicability, Edit, Span};

use crate::scope::{DeclKind, Scopes};
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `catch (Base &e) { throw e; }` throws a new exception copied from `e` as a `Base`; an exception
/// of a derived class loses its type. `throw;` rethrows the original object.
pub(crate) struct RethrowCopy(RuleInfo);

impl RethrowCopy {
    pub(crate) fn new() -> Self {
        Self(info(
            "rethrow-copy",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a handler throws the exception it caught by name, which throws a copy of its static type instead of the original",
        ))
    }
}

impl Default for RethrowCopy {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RethrowCopy {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("catch") {
            return;
        }
        let scopes = Scopes::of(cx);
        for throw in cx.nodes_of(THROW_EXPR) {
            let Some(operand) = throw.first_child().map(unparen) else { continue };
            let Some(decl) = scopes.decl_of(operand) else { continue };
            let Some(clause) = decl.node.parent().filter(|p| p.kind() == CATCH_CLAUSE) else { continue };
            if decl.kind != DeclKind::Parameter || !throw.ancestors().any(|a| a == clause) {
                continue;
            }
            let range = throw.text_range();
            cx.report(throw, "this throws a copy of the caught exception, not the exception itself")
                .note("`throw;` rethrows the original object with its type")
                .fix(
                    Applicability::Unsafe,
                    "rethrow the original exception",
                    vec![Edit { span: Span::new(range.start, range.end), replacement: "throw".to_owned() }],
                )
                .emit();
        }
    }
}
