use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ASSIGN_STMT, IDENT, INC_DEC_STMT, NAME, SELECTOR_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{Decl, DeclKind, Scopes, Target};
use crate::syntax::unparen;

/// `b.N = 1000` in a benchmark: the testing package chooses `b.N` and runs the benchmark
/// with growing values until the timing is stable, then divides the time by it. A
/// benchmark that sets it itself reports a time per operation that is wrong.
///
/// Reported are assignments and increments of the field `N` of a parameter declared as
/// `*testing.B`.
pub(crate) struct BenchmarkNAssigned(RuleInfo);

impl BenchmarkNAssigned {
    pub(crate) fn new() -> Self {
        Self(info(
            "benchmark-n-assigned",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a benchmark changes `b.N`, which the testing package sets and divides by",
        ))
    }
}

impl Default for BenchmarkNAssigned {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BenchmarkNAssigned {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_STMT, INC_DEC_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut targets = Vec::new();
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            targets.extend(stmt.first_child().into_iter().flat_map(tx0_syntax::SyntaxNode::children));
        }
        for stmt in cx.nodes_of(INC_DEC_STMT) {
            targets.extend(stmt.first_child());
        }
        targets.sort_by_key(|n| n.text_range().start);
        for target in targets {
            let target = unparen(target);
            if target.kind() != SELECTOR_EXPR || target.child_token(IDENT).is_none_or(|f| f.text() != b"N") {
                continue;
            }
            let Some(base) = target.first_child().map(unparen).filter(|b| b.kind() == NAME) else { continue };
            let Target::Decl(Decl { kind: DeclKind::Param, ty: Some(ty), .. }) = scopes.resolve(base) else {
                continue;
            };
            let written: String = cx.text_of(ty).chars().filter(|c| !c.is_whitespace()).collect();
            if written != "*testing.B" {
                continue;
            }
            let shown = cx.text_of(target).to_owned();
            cx.report(target, format!("`{shown}` is set by the testing package and must not be changed"))
                .note("loop `for range b.N` or `for b.Loop()` and let the testing package choose the count")
                .emit();
        }
    }
}
