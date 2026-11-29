use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    BLOCK, CALL_EXPR, FOR_STMT, FUNC_LIT, GO_STMT, IDENT, NAME, RANGE_CLAUSE, SEND_STMT, SHORT_VAR_DECL,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Decl, Scopes, Target};
use crate::syntax::{arguments, enclosing_function, is_builtin_call, unparen};

/// ```go
/// jobs := make(chan job)
/// go func() {
///     for j := range jobs {
///         run(j)
///     }
/// }()
/// for _, j := range batch {
///     jobs <- j
/// }
/// return nil // jobs is never closed
/// ```
/// A `range` over a channel ends only when the channel is closed. The function sends its
/// values and returns, but never closes the channel, so the goroutine waits for the next
/// value forever, with everything it holds.
///
/// The channel must be a local variable made in the function by `make` of a channel type.
/// A function literal that the function starts with `go` must range over it, and the
/// function, or literals inside it, must send on it. Any other use of the channel, such as
/// `close`, a receive, passing it to a function, storing or returning it, leaves the
/// channel alone, since someone else may close it. So do sends inside a `for` without a
/// condition, whose function may never return, and channels of `main`, whose return ends
/// the program.
pub(crate) struct GoroutineRangeNeverClosed(RuleInfo);

impl GoroutineRangeNeverClosed {
    pub(crate) fn new() -> Self {
        Self(info(
            "goroutine-range-never-closed",
            Tier::All,
            Level::Warning,
            &["bug", "concurrency", "resources"],
            "a goroutine ranges over a channel that the function sends on but never closes, so it waits forever",
        ))
    }
}

impl Default for GoroutineRangeNeverClosed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GoroutineRangeNeverClosed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SHORT_VAR_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("range") {
            return;
        }
        let scopes = Scopes::of(cx);
        for decl in cx.nodes_of(SHORT_VAR_DECL) {
            let Some(name) =
                decl.first_child().and_then(SyntaxNode::first_child).filter(|n| n.kind() == NAME)
            else {
                continue;
            };
            let target = scopes.resolve(name);
            let Target::Decl(Decl { node, value: Some(value), .. }) = target else { continue };
            if node != decl || !made_channel(&scopes, value) {
                continue;
            }
            let Some(function) = enclosing_function(decl) else { continue };
            // The program ends when `main` returns, goroutines and all.
            if function.child_token(IDENT).is_some_and(|n| n.text() == b"main") {
                continue;
            }
            let (mut ranges, mut sends, mut other) = (Vec::new(), 0, false);
            for use_ in function
                .descendants()
                .filter(|n| n.kind() == NAME && *n != name && scopes.resolve(*n) == target)
            {
                match classify(use_, function) {
                    Some(Use::GoroutineRange(go)) => ranges.push(go),
                    Some(Use::Send) => sends += 1,
                    None => other = true,
                }
            }
            if other || sends == 0 {
                continue;
            }
            let [go] = ranges.as_slice() else { continue };
            let channel = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(
                *go,
                format!("this goroutine ranges over `{channel}`, which is never closed, so it waits forever after the last send"),
            )
            .label(decl, "made here")
            .note(format!("close `{channel}` after the last send, as with `defer close({channel})` in the sender"))
            .emit();
        }
    }
}

/// A use of the channel.
enum Use<'a> {
    /// The value of a `range` in a function literal that the function starts with `go`:
    /// the `go` statement.
    GoroutineRange(SyntaxNode<'a>),
    /// A send on the channel that may be the last one.
    Send,
}

fn classify<'a>(name: SyntaxNode<'a>, function: SyntaxNode<'a>) -> Option<Use<'a>> {
    let parent = name.parent()?;
    if parent.kind() == SEND_STMT && parent.first_child() == Some(name) {
        // A send in an endless loop belongs to a function that may never return.
        let endless = parent
            .ancestors()
            .take_while(|a| *a != function)
            .any(|a| a.kind() == FOR_STMT && a.children().all(|c| c.kind() == BLOCK));
        return (!endless).then_some(Use::Send);
    }
    if parent.kind() == RANGE_CLAUSE && parent.children().last() == Some(name) {
        let literal = enclosing_function(parent).filter(|f| f.kind() == FUNC_LIT)?;
        let go = literal.parent().filter(|c| c.kind() == CALL_EXPR).and_then(SyntaxNode::parent)?;
        return (go.kind() == GO_STMT && enclosing_function(literal) == Some(function))
            .then_some(Use::GoroutineRange(go));
    }
    None
}

/// Whether an expression is `make(chan T)` or `make(chan T, n)`.
fn made_channel(scopes: &Scopes<'_>, value: SyntaxNode<'_>) -> bool {
    let value = unparen(value);
    is_builtin_call(scopes, value, "make")
        && arguments(value).first().is_some_and(|ty| ty.kind() == tx0_go::kind::CHAN_TYPE)
}
