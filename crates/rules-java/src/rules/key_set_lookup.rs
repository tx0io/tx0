use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{FOREACH_STMT, LOCAL_VAR_DECL, METHOD_CALL, NAME_REF};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{Call, one_line, same_tokens, unparen};

/// `for (String key : counts.keySet()) { use(counts.get(key)); }` looks every key up
/// again to get its value. Iterating over `counts.entrySet()` gives key and value together,
/// without the extra lookups.
pub(crate) struct KeySetLookup(RuleInfo);

impl KeySetLookup {
    pub(crate) fn new() -> Self {
        Self(info(
            "key-set-lookup",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a loop over a map's keys looks each value up again with `get`",
        ))
    }
}

impl Default for KeySetLookup {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for KeySetLookup {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOREACH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(FOREACH_STMT) {
            let mut children = stmt.children();
            let (Some(decl), Some(iterable), Some(body)) =
                (children.next(), children.next(), children.next())
            else {
                continue;
            };
            if decl.kind() != LOCAL_VAR_DECL {
                continue;
            }
            let Some(keys) = Call::of(unparen(iterable)).filter(|c| c.named("keySet") && c.arg_count() == 0)
            else {
                continue;
            };
            let Some(map) = keys.receiver else { continue };
            let Some(declarator) = decl.child(tx0_java::kind::DECLARATOR) else { continue };
            let lookup = body.descendants().filter(|n| n.kind() == METHOD_CALL).find(|n| {
                let Some(call) = Call::of(*n) else { return false };
                call.named("get")
                    && call.receiver.is_some_and(|r| same_tokens(unparen(r), unparen(map)))
                    && call.arguments().next().is_some_and(|a| is_key(&scopes, a, declarator))
            });
            let Some(lookup) = lookup else { continue };
            let text = one_line(cx, map);
            cx.report(lookup, format!("each value of `{text}` is looked up again by its key"))
                .note("iterate over `entrySet()` to get keys and values together")
                .emit();
        }
    }
}

fn is_key(scopes: &Scopes<'_>, arg: SyntaxNode<'_>, declarator: SyntaxNode<'_>) -> bool {
    let arg = unparen(arg);
    arg.kind() == NAME_REF && matches!(scopes.resolve(arg), Target::Variable(v) if v.node == declarator)
}
