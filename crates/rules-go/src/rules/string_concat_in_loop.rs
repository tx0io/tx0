use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ASSIGN_STMT, FOR_STMT, FUNC_LIT, NAME, PLUS_EQ};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{Decl, DeclKind, Scopes, Target};
use crate::syntax::{inside, unparen};

/// `for _, line := range lines { out += line + "\n" }`: a string cannot grow, so each `+=`
/// copies everything collected so far into a new string, and the loop takes time that
/// grows with the square of the result. A `strings.Builder` appends in place.
///
/// Reported is `s += ...` inside a `for` loop, where `s` is a local variable declared
/// outside the loop as a `string` or with a string literal.
pub(crate) struct StringConcatInLoop(RuleInfo);

impl StringConcatInLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-concat-in-loop",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a string grows by `+=` in a loop, which copies it on every iteration",
        ))
    }
}

impl Default for StringConcatInLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringConcatInLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("+=") {
            return;
        }
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            if stmt.child_token(PLUS_EQ).is_none() {
                continue;
            }
            let Some(target) = stmt.first_child().and_then(tx0_syntax::SyntaxNode::first_child).map(unparen)
            else {
                continue;
            };
            if target.kind() != NAME {
                continue;
            }
            let Target::Decl(Decl { kind: DeclKind::Var, node, ty, value, package_level: false, .. }) =
                scopes.resolve(target)
            else {
                continue;
            };
            let string = ty.is_some_and(|t| t.text() == b"string")
                || value.is_some_and(|v| v.first_token().is_some_and(|t| t.kind() == tx0_go::kind::STRING));
            if !string {
                continue;
            }
            let looped = stmt
                .ancestors()
                .take_while(|a| a.kind() != FUNC_LIT)
                .find(|a| a.kind() == FOR_STMT)
                .is_some_and(|l| !inside(node, l));
            if looped {
                cx.report(stmt, format!("`{}` is copied on every iteration", cx.text_of(target)))
                    .note("collect the parts in a `strings.Builder`")
                    .emit();
            }
        }
    }
}
