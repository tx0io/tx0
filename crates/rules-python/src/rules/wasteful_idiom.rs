use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    CALL_EXPR, COMPARE_EXPR, IN_KW, LIST_EXPR, LITERAL, MINUS, SUBSCRIPT_EXPR, UNARY_EXPR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::{Element, SyntaxNode};

use super::info;
use crate::api::{Args, callee_last};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// Builtins used the long way round, doing more work than the result needs:
///
/// - `sorted(xs)[0]` and `sorted(xs)[-1]` sort everything to find one element, where
///   `min(xs)` and `max(xs)` look at each element once;
/// - `list(xs)[0]` copies an iterable to read its first item, where `next(iter(xs))`
///   reads only that;
/// - `sum(lists, [])` makes a new list for every addition, which takes quadratic time,
///   where `itertools.chain.from_iterable` or a comprehension does not;
/// - `key in d.keys()` builds a view to search where `key in d` asks the dict directly.
pub(crate) struct WastefulIdiom(RuleInfo);

impl WastefulIdiom {
    pub(crate) fn new() -> Self {
        Self(info(
            "wasteful-idiom",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a builtin is used in a way that does more work than the result needs",
        ))
    }
}

impl Default for WastefulIdiom {
    fn default() -> Self {
        Self::new()
    }
}

/// The integer an index is, for `0` and `-1`.
fn index(node: SyntaxNode<'_>) -> Option<i32> {
    let node = unparen(node);
    if node.kind() == LITERAL && node.text() == b"0" {
        return Some(0);
    }
    let negative = node.kind() == UNARY_EXPR && node.first_token().is_some_and(|t| t.kind() == MINUS);
    (negative && node.first_child().is_some_and(|n| n.text() == b"1")).then_some(-1)
}

impl Rule for WastefulIdiom {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        let mut found: Vec<(SyntaxNode<'_>, String)> = Vec::new();
        for subscript in cx.nodes_of(SUBSCRIPT_EXPR) {
            let mut parts = subscript.children();
            let (Some(base), Some(at)) = (parts.next().map(unparen), parts.next()) else { continue };
            let Some(at) = index(at) else { continue };
            if base.kind() != CALL_EXPR || !matches!(callee_last(base), Some(b"sorted" | b"list")) {
                continue;
            }
            let Some(args) = Args::of(base) else { continue };
            if args.positional.len() != 1 || args.unpacked || args.keywords.iter().any(|(k, _)| *k != b"key")
            {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(name) = base.first_child().and_then(|c| scopes.builtin(c)) else { continue };
            let message = match (name, at, args.keywords.is_empty()) {
                ("sorted", 0, _) => {
                    "`sorted(...)[0]` sorts everything to find the smallest; `min` looks once".to_owned()
                }
                ("sorted", -1, _) => {
                    "`sorted(...)[-1]` sorts everything to find the largest; `max` looks once".to_owned()
                }
                ("list", 0, true) => {
                    "`list(...)[0]` copies everything to read the first item; `next(iter(...))` reads one"
                        .to_owned()
                }
                _ => continue,
            };
            found.push((subscript, message));
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if callee_last(call) != Some(b"sum") {
                continue;
            }
            let Some(args) = Args::of(call) else { continue };
            let Some(start) = args.get(1, "start").map(unparen) else { continue };
            if start.kind() != LIST_EXPR || start.first_child().is_some() {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if call.first_child().and_then(|c| scopes.builtin(c)) == Some("sum") {
                found.push((
                    call,
                    "`sum(..., [])` copies the list at every step, which takes quadratic time".to_owned(),
                ));
            }
        }
        for compare in cx.nodes_of(COMPARE_EXPR) {
            let elements: Vec<Element<'_>> = compare.elements().collect();
            for (at, element) in elements.iter().enumerate() {
                let Element::Token(op) = *element else { continue };
                if op.kind() != IN_KW {
                    continue;
                }
                let Some(right) = elements[at + 1..].iter().find_map(|e| e.into_node()).map(unparen) else {
                    continue;
                };
                let keys = right.kind() == CALL_EXPR
                    && callee_last(right) == Some(b"keys")
                    && Args::of(right).is_some_and(|a| a.positional.is_empty() && a.keywords.is_empty())
                    && right.first_child().is_some_and(|c| c.kind() == tx0_python::kind::ATTRIBUTE_EXPR);
                if keys {
                    found.push((
                        right,
                        "`in` on `.keys()` builds a view to search; `in` on the mapping asks it directly"
                            .to_owned(),
                    ));
                }
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
