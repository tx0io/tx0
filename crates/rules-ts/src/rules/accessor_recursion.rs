use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, GET_ACCESSOR, SET_ACCESSOR, THIS_EXPR};

use super::info;
use crate::scope::{Access, access};
use crate::syntax::{in_nested_function, member, member_name_token, recovered, token_str, unparen};

/// `get name() { return this.name; }`, `set name(v) { this.name = v; }`: a getter that
/// reads its own property calls itself, and a setter that assigns its own property calls
/// itself, without end, until the stack overflows. A field with another name, often
/// `_name` or `#name`, was meant to hold the value.
///
/// Reported are reads of `this.<name>` in a getter and writes to it in a setter of the same
/// name, outside nested functions and outside conditions, loops and `try`, where the
/// access may be guarded, as a getter that fills a cache on its first call and reads it
/// again does.
pub(crate) struct AccessorRecursion(RuleInfo);

impl AccessorRecursion {
    pub(crate) fn new() -> Self {
        Self(info(
            "accessor-recursion",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a getter reads or a setter writes its own property, which recurses without end",
        ))
    }
}

impl Default for AccessorRecursion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AccessorRecursion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [GET_ACCESSOR, SET_ACCESSOR] {
            for accessor in cx.nodes_of(kind) {
                let Some(own) = member_name_token(accessor).map(token_str) else { continue };
                let Some(body) = accessor.child(BLOCK) else { continue };
                for node in body.descendants() {
                    let Some((object, name)) = member(node) else { continue };
                    if name != own
                        || unparen(object).kind() != THIS_EXPR
                        || in_nested_function(node, body)
                        || conditional(node, body)
                    {
                        continue;
                    }
                    let how = access(node);
                    let recursive = if kind == GET_ACCESSOR { how != Access::Write } else { how.writes() };
                    if !recursive || recovered(node) {
                        continue;
                    }
                    let what = if kind == GET_ACCESSOR { "getter reads" } else { "setter writes" };
                    cx.report(node, format!("this {what} `{own}` itself, which calls it again without end"))
                        .emit();
                }
            }
        }
    }
}

/// Whether a node runs only under a condition inside the accessor body.
fn conditional(node: tx0_syntax::SyntaxNode<'_>, body: tx0_syntax::SyntaxNode<'_>) -> bool {
    node.ancestors().take_while(|a| *a != body).any(|a| {
        let kind = a.kind();
        [
            tx0_ts::kind::IF_STMT,
            tx0_ts::kind::CONDITIONAL_EXPR,
            tx0_ts::kind::TRY_STMT,
            tx0_ts::kind::SWITCH_STMT,
        ]
        .contains(&kind)
            || crate::syntax::LOOPS.contains(&kind)
            || crate::syntax::operation(a).is_some_and(|o| matches!(o.operator, "&&" | "||" | "??"))
    })
}
