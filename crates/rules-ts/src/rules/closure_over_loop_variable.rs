use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARG_LIST, CALL_EXPR, FOR_IN_STMT, FOR_OF_STMT, FOR_STMT, NAME, NAME_REF, NEW_EXPR, VAR_DECL, VAR_KW,
};

use super::{calls, info, shape};
use crate::scope::{Scopes, Target};

/// A function created in a loop that uses the loop's counter sees the variable, not its
/// value at the time, when the counter is declared with `var`: `for (var i = 0; i < n;
/// i++) setTimeout(() => log(i))` logs `n` every time. With `let` each iteration gets a
/// binding of its own and the function sees the value it was created with.
///
/// Reported is the first use, inside a function written in the body of a `for`, `for-in`
/// or `for-of` loop, of a variable that the head of that loop declares with `var`.
/// Functions that run before the loop moves on are left alone: those passed directly to
/// array methods that call them at once, such as `forEach`, `map` or `filter`, and the
/// executor of `new Promise`.
pub(crate) struct ClosureOverLoopVariable(RuleInfo);

impl ClosureOverLoopVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "closure-over-loop-variable",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a function created in a loop uses a `var` counter that the loop keeps changing",
        ))
    }
}

impl Default for ClosureOverLoopVariable {
    fn default() -> Self {
        Self::new()
    }
}

/// Methods that call their callback before they return.
const IMMEDIATE: [&[u8]; 14] = [
    b"forEach",
    b"map",
    b"filter",
    b"find",
    b"findIndex",
    b"findLast",
    b"findLastIndex",
    b"some",
    b"every",
    b"reduce",
    b"reduceRight",
    b"flatMap",
    b"sort",
    b"replace",
];

impl Rule for ClosureOverLoopVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let functions: Vec<_> = shape::functions(cx).collect();
        let mut found = Vec::new();
        for function in functions {
            let Some(lp) = enclosing_loop(function) else { continue };
            if called_at_once(function) {
                continue;
            }
            let counters: Vec<_> = var_counters(lp)
                .into_iter()
                .filter_map(|n| match scopes.resolve(n) {
                    Target::Variable(var) => Some(var),
                    _ => None,
                })
                .collect();
            if counters.is_empty() {
                continue;
            }
            let mut reported = Vec::new();
            for name in function.descendants().filter(|n| n.kind() == NAME_REF) {
                let Target::Variable(var) = scopes.resolve(name) else { continue };
                if counters.contains(&var) && !reported.contains(&var) {
                    reported.push(var);
                    found.push(name);
                }
            }
        }
        found.sort_by_key(|n| n.id().0);
        for name in found {
            let message = format!(
                "this function sees `{}` as the loop leaves it, not its value when it was created",
                String::from_utf8_lossy(name.text())
            );
            cx.report(name, message).emit();
        }
    }
}

/// The `for` loop whose body a function is written in, directly and not inside another
/// function.
fn enclosing_loop(function: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut child = function;
    for ancestor in function.ancestors() {
        if shape::is_function(ancestor) {
            return None;
        }
        if [FOR_STMT, FOR_IN_STMT, FOR_OF_STMT].contains(&ancestor.kind()) {
            // Only the body runs once per iteration.
            return (ancestor.children().last() == Some(child)).then_some(ancestor);
        }
        child = ancestor;
    }
    None
}

/// The names that the head of a loop declares with `var`.
fn var_counters(lp: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    let Some(decl) = lp.children().find(|c| c.kind() == VAR_DECL) else { return Vec::new() };
    if decl.child_token(VAR_KW).is_none() {
        return Vec::new();
    }
    decl.descendants().filter(|n| n.kind() == NAME).collect()
}

/// Whether a function is an argument of a method that calls it before returning, or the
/// executor of a promise.
fn called_at_once(function: SyntaxNode<'_>) -> bool {
    let Some(call) =
        function.parent().filter(|p| p.kind() == ARG_LIST).and_then(tx0_syntax::SyntaxNode::parent)
    else {
        return false;
    };
    let name = calls::name(call);
    (call.kind() == CALL_EXPR && name.is_some_and(|n| IMMEDIATE.contains(&n)))
        || (call.kind() == NEW_EXPR && name == Some(b"Promise"))
}
