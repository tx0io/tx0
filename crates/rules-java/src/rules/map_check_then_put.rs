use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use tx0_java::kind::{BLOCK, ELSE_KW, EXPR_STMT, IF_STMT};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, negates, operation, same_tokens, unparen};

/// `if (!map.containsKey(k)) map.put(k, v);` looks the key up twice and, on a concurrent
/// map, races. `putIfAbsent` and `computeIfAbsent` do the check and the write together.
///
/// Reported is an `if` without `else` whose condition is `!map.containsKey(k)`, or
/// `map.get(k) == null`, and whose body is only `map.put(k, ...)` on the same map and key.
///
/// Not reported where the build file names a Java before 8.
pub(crate) struct MapCheckThenPut(RuleInfo);

impl MapCheckThenPut {
    pub(crate) fn new() -> Self {
        Self(info(
            "map-check-then-put",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a map is checked for a key and then written to, where `putIfAbsent` or `computeIfAbsent` does both in one call",
        ))
    }
}

impl Default for MapCheckThenPut {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MapCheckThenPut {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::before(cx, 8) {
            return;
        }
        let mut found = Vec::new();
        for stmt in cx.nodes_of(IF_STMT) {
            if stmt.child_token(ELSE_KW).is_some() {
                continue;
            }
            let Some(condition) = stmt.first_child().map(unparen) else { continue };
            let Some((map, key)) = absent_test(condition) else { continue };
            let Some(body) = stmt.children().nth(1) else { continue };
            let only = if body.kind() == BLOCK {
                let mut items = body.children();
                match (items.next(), items.next()) {
                    (Some(s), None) => s,
                    _ => continue,
                }
            } else {
                body
            };
            let puts = only.kind() == EXPR_STMT
                && only.first_child().and_then(Call::of).is_some_and(|c| {
                    c.named("put")
                        && c.arg_count() == 2
                        && c.receiver.is_some_and(|r| same_tokens(r, map))
                        && c.arguments().next().is_some_and(|k| same_tokens(k, key))
                });
            if puts {
                found.push(stmt);
            }
        }
        for stmt in found {
            let Some(keyword) = stmt.first_token() else { continue };
            super::facts::report_token(
                cx,
                keyword,
                "`putIfAbsent` or `computeIfAbsent` checks and writes in one call",
            );
        }
    }
}

/// The map and key of `!map.containsKey(key)` or `map.get(key) == null`.
fn absent_test(condition: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, SyntaxNode<'_>)> {
    if negates(condition) {
        let call = Call::of(unparen(condition.first_child()?))?;
        if call.named("containsKey") && call.arg_count() == 1 {
            return Some((call.receiver?, call.arguments().next()?));
        }
        return None;
    }
    let op = operation(condition).filter(|o| o.operator == "==")?;
    let (left, right) = (unparen(op.left), unparen(op.right));
    let get = if right.text() == b"null" {
        left
    } else if left.text() == b"null" {
        right
    } else {
        return None;
    };
    let call = Call::of(get).filter(|c| c.named("get") && c.arg_count() == 1)?;
    Some((call.receiver?, call.arguments().next()?))
}
