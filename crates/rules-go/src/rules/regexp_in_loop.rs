use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ARG_LIST, BLOCK, CALL_EXPR, FOR_STMT, FUNC_DECL, FUNC_LIT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes};

/// `regexp.MustCompile` or `regexp.Compile` with a constant pattern inside a loop: the
/// same expression is compiled again on every iteration.
///
/// The pattern must be a constant string as [`Scopes::constant_string`] reads it, and the
/// call must be in the body of the loop, not in a function literal inside it.
pub(crate) struct RegexpInLoop(RuleInfo);

impl RegexpInLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "regexp-in-loop",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a constant regular expression is compiled on every iteration of a loop",
        ))
    }
}

impl Default for RegexpInLoop {
    fn default() -> Self {
        Self::new()
    }
}

const COMPILE: [&str; 4] = ["Compile", "CompilePOSIX", "MustCompile", "MustCompilePOSIX"];

impl Rule for RegexpInLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["regexp"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"regexp") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(callee) = call.first_child() else { continue };
            let Some((b"regexp", function)) = scopes.imported(callee) else { continue };
            if !COMPILE.iter().any(|c| c.as_bytes() == function) {
                continue;
            }
            let mut args = call.child(ARG_LIST).into_iter().flat_map(SyntaxNode::children);
            let (Some(pattern), None) = (args.next(), args.next()) else { continue };
            if scopes.constant_string(pattern).is_none() {
                continue;
            }
            let in_loop = call
                .ancestors()
                .take_while(|n| n.kind() != FUNC_LIT && n.kind() != FUNC_DECL)
                .any(|n| n.kind() == BLOCK && n.parent().is_some_and(|p| p.kind() == FOR_STMT));
            if in_loop {
                let callee = cx.text_of(callee);
                cx.report(call, format!("`{callee}` compiles the same pattern on every iteration"))
                    .note("compile it once, before the loop or in a package-level variable")
                    .emit();
            }
        }
    }
}
