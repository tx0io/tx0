use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{Element, SyntaxNode};
use tx0_ts::kind::{
    AWAIT_EXPR, AWAIT_KW, BREAK_STMT, FOR_IN_STMT, FOR_OF_STMT, FOR_STMT, RETURN_STMT, SEMICOLON, SWITCH_STMT,
};

use super::info;
use crate::syntax::{FUNCTIONS, LOOPS, in_nested_function};

/// `for (const url of urls) { await fetch(url); }`: each iteration waits for the previous
/// one, so independent operations run one after another instead of together, as
/// `Promise.all` would run them.
///
/// Often the order matters, for example when each step needs the previous result or the
/// work must be throttled, which is why this rule is recommended rather than on by default.
/// Only loops over a collection or a range are checked, `for`, `for-of` and `for-in`:
/// `while` loops that await are usually polling or retrying, and so are loops that `break`
/// or `return` depending on what they awaited. Only `await` in the parts of a loop that
/// run on every iteration counts: the body, the condition and the update, not the
/// initialization or the iterable of `for-of`. Loops written with `for await` are
/// sequential by design and left alone, and so is `await` in a function defined inside a
/// loop.
pub(crate) struct AwaitInLoop(RuleInfo);

impl AwaitInLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "await-in-loop",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "`await` inside a loop runs the iterations one after another",
        ))
    }
}

impl Default for AwaitInLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AwaitInLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[AWAIT_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(AWAIT_EXPR) {
            let mut child = expr;
            for ancestor in expr.ancestors() {
                if FUNCTIONS.contains(&ancestor.kind()) {
                    break;
                }
                if LOOPS.contains(&ancestor.kind()) && repeated(ancestor, child) {
                    if independent(ancestor) {
                        cx.report(expr, "this `await` waits for each iteration of the loop in turn")
                            .label(ancestor, "in this loop")
                            .note("independent operations can run together with `Promise.all`")
                            .emit();
                    }
                    break;
                }
                child = ancestor;
            }
        }
    }
}

/// Whether a loop goes over a collection or a range, without `for await`, and finishes
/// every iteration: it has no `break` or `return` of its own.
fn independent(lp: SyntaxNode<'_>) -> bool {
    let kind = lp.kind();
    if ![FOR_STMT, FOR_OF_STMT, FOR_IN_STMT].contains(&kind) || lp.child_token(AWAIT_KW).is_some() {
        return false;
    }
    !lp.descendants().any(|n| {
        (n.kind() == RETURN_STMT && !in_nested_function(n, lp)) || (n.kind() == BREAK_STMT && breaks(n, lp))
    })
}

/// Whether a `break` inside a loop leaves it.
fn breaks(brk: SyntaxNode<'_>, lp: SyntaxNode<'_>) -> bool {
    if brk.first_child().is_some() {
        return !in_nested_function(brk, lp);
    }
    !brk.ancestors()
        .take_while(|a| *a != lp)
        .any(|a| FUNCTIONS.contains(&a.kind()) || LOOPS.contains(&a.kind()) || a.kind() == SWITCH_STMT)
}

/// Whether the part `child` of a loop runs on every iteration.
fn repeated(lp: SyntaxNode<'_>, child: SyntaxNode<'_>) -> bool {
    let kind = lp.kind();
    if kind == FOR_OF_STMT || kind == FOR_IN_STMT {
        // The head binds each value and the body runs; the iterable runs once.
        let parts: Vec<SyntaxNode<'_>> = lp.children().collect();
        return parts.first() == Some(&child) || parts.last() == Some(&child);
    }
    if kind == FOR_STMT {
        // Everything after the first semicolon repeats.
        let mut after_init = false;
        for element in lp.elements() {
            match element {
                Element::Token(t) if t.kind() == SEMICOLON => after_init = true,
                Element::Node(n) if n == child => return after_init,
                _ => {}
            }
        }
        return false;
    }
    true
}
