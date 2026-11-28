use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARRAY_ACCESS, ASSIGN_EXPR, BLOCK, EXPR_STMT, METHOD_CALL};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{Call, may_vary, one_line, operation, same_tokens, unparen};

/// `headers.put("Accept", json); headers.put("Accept", xml);` stores a value and replaces it
/// in the next statement, before anything could read it: the first value is lost. The same
/// holds for `values[i] = a; values[i] = b;`. Usually the second key or index was meant to
/// be a different one.
///
/// Reported are two statements in a row that `put` to the same map with the same key, or
/// assign to the same array element, when key and index have no side effects and the
/// second value does not read the map or array.
pub(crate) struct OverwrittenEntry(RuleInfo);

impl OverwrittenEntry {
    pub(crate) fn new() -> Self {
        Self(info(
            "overwritten-entry",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a map entry or array element is written twice in a row, losing the first value",
        ))
    }
}

impl Default for OverwrittenEntry {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OverwrittenEntry {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BLOCK])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for block in cx.nodes_of(BLOCK) {
            let statements: Vec<SyntaxNode<'_>> = block.children().collect();
            for pair in statements.windows(2) {
                let (Some(first), Some(second)) = (store(pair[0]), store(pair[1])) else { continue };
                let same = same_tokens(first.target, second.target) && same_tokens(first.key, second.key);
                if !same || may_vary(first.key) || may_vary(first.target) {
                    continue;
                }
                let reads = second.value.descendants().any(|n| same_tokens(n, second.target));
                if reads {
                    continue;
                }
                let target = one_line(cx, first.target);
                let key = one_line(cx, first.key);
                cx.report(pair[1], format!("this replaces the value just stored at `{key}` in `{target}`"))
                    .label(pair[0], "the value stored here is never read")
                    .emit();
            }
        }
    }
}

/// A statement that stores a value under a key: `target.put(key, value);` or
/// `target[key] = value;`.
struct Store<'a> {
    target: SyntaxNode<'a>,
    key: SyntaxNode<'a>,
    value: SyntaxNode<'a>,
}

fn store(stmt: SyntaxNode<'_>) -> Option<Store<'_>> {
    if stmt.kind() != EXPR_STMT {
        return None;
    }
    let expr = stmt.first_child()?;
    if expr.kind() == METHOD_CALL {
        let call = Call::of(expr).filter(|c| c.named("put") && c.arg_count() == 2)?;
        let mut args = call.arguments();
        return Some(Store {
            target: unparen(call.receiver?),
            key: unparen(args.next()?),
            value: args.next()?,
        });
    }
    if expr.kind() == ASSIGN_EXPR {
        let op = operation(expr).filter(|op| op.operator == "=")?;
        let access = unparen(op.left);
        if access.kind() != ARRAY_ACCESS {
            return None;
        }
        let mut parts = access.children();
        return Some(Store { target: unparen(parts.next()?), key: unparen(parts.next()?), value: op.right });
    }
    None
}
