use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{BINARY_EXPR, CALL_EXPR, INDEX_EXPR, MEMBER_EXPR};

use super::info;
use crate::syntax::{may_vary, operation, same_tokens, unparen};

/// `user && user.name` tests an object and then reads a property of it, which
/// `user?.name` writes once. The two differ only in what they give for a falsy `user` that
/// is not `null` or `undefined`, such as `0` or `""`, where `&&` gives that value and `?.`
/// reads the property.
///
/// Reported are `a && a.b`, `a && a[b]` and `a && a.b()` where the right operand starts
/// with exactly the left one and the left one has no effects. Because of the difference
/// for falsy values there is no fix, and this is a strict rule.
///
/// Not reported in a JavaScript file whose `package.json` names an older Node in
/// `engines.node`: `?.` came with Node 14.
pub(crate) struct OptionalChainCandidate(RuleInfo);

impl OptionalChainCandidate {
    pub(crate) fn new() -> Self {
        Self(info(
            "optional-chain-candidate",
            Tier::All,
            Level::Warning,
            &["style"],
            "`a && a.b` tests an object before reading from it where `?.` would",
        ))
    }
}

impl Default for OptionalChainCandidate {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OptionalChainCandidate {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PACKAGE)
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::syntax_before(cx, (14, 0)) {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|op| op.operator == "&&") else { continue };
            let left = unparen(op.left);
            // The cheap test goes first: in a long chain the left operand is the whole chain
            // before it, and `may_vary` looks at all of it.
            if !starts_with(unparen(op.right), left) || may_vary(left) {
                continue;
            }
            cx.report(expr, "this tests an object before reading from it; `?.` says the same").emit();
        }
    }
}

/// Whether `expr` is a member access, element access or call whose object, at some depth,
/// is written exactly like `base`.
fn starts_with(expr: SyntaxNode<'_>, base: SyntaxNode<'_>) -> bool {
    let mut current = expr;
    loop {
        if ![MEMBER_EXPR, INDEX_EXPR, CALL_EXPR].contains(&current.kind()) {
            return false;
        }
        let Some(object) = current.first_child().map(unparen) else { return false };
        if same_tokens(object, base) {
            return current.kind() != CALL_EXPR;
        }
        current = object;
    }
}
