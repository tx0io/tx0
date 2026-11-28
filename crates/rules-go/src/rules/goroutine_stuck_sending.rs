use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    ARROW, CALL_EXPR, CHAN_TYPE, COMM_CLAUSE, FOR_STMT, FUNC_LIT, GO_STMT, NAME, SELECT_STMT, SEND_STMT,
    SHORT_VAR_DECL, UNARY_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Decl, Scopes, Target};
use crate::syntax::{arguments, enclosing_function, int_value, is_builtin_call, unparen};

/// ```go
/// ch := make(chan result)
/// go func() { ch <- fetch() }()
/// select {
/// case r := <-ch:
///     return r, nil
/// case <-ctx.Done():
///     return result{}, ctx.Err()
/// }
/// ```
/// When the other case wins, nobody receives from `ch` any more, and since it has no buffer
/// the goroutine blocks on its send forever, with everything it holds. A buffer of one lets
/// the send complete either way.
///
/// The channel must be a local variable made in the function by `make` of a channel type
/// without a size, or with the literal size `0`. A function literal that the function
/// starts with `go` must send on it, outside of loops and of `select` statements, and the
/// function itself must receive from it only in one case of a `select` that has another
/// case or a `default` and is not in a loop. The channel must not be
/// used in any other way, so no one else can be receiving.
pub(crate) struct GoroutineStuckSending(RuleInfo);

impl GoroutineStuckSending {
    pub(crate) fn new() -> Self {
        Self(info(
            "goroutine-stuck-sending",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency", "resources"],
            "a goroutine sends its result on an unbuffered channel that the function may stop waiting for, and then blocks forever",
        ))
    }
}

impl Default for GoroutineStuckSending {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GoroutineStuckSending {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SHORT_VAR_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for decl in cx.nodes_of(SHORT_VAR_DECL) {
            let Some(name) =
                decl.first_child().and_then(SyntaxNode::first_child).filter(|n| n.kind() == NAME)
            else {
                continue;
            };
            let target = scopes.resolve(name);
            let Target::Decl(Decl { node, value: Some(value), .. }) = target else { continue };
            if node != decl || !unbuffered(&scopes, value) {
                continue;
            }
            let Some(function) = enclosing_function(decl) else { continue };
            let (mut sends, mut select_receives, mut other) = (Vec::new(), Vec::new(), false);
            for use_ in function
                .descendants()
                .filter(|n| n.kind() == NAME && *n != name && scopes.resolve(*n) == target)
            {
                match classify(use_, function) {
                    Some(Use::GoroutineSend(send)) => sends.push(send),
                    Some(Use::SelectReceive(select)) => select_receives.push(select),
                    None => other = true,
                }
            }
            let [select] = select_receives.as_slice() else { continue };
            if other || sends.is_empty() || select.children().filter(|c| c.kind() == COMM_CLAUSE).count() < 2
            {
                continue;
            }
            let channel = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(
                sends[0],
                format!("this send blocks forever if the `select` stops waiting for `{channel}`"),
            )
            .label(*select, "may take another case and never receive")
            .note(format!("give `{channel}` a buffer of one, so the send completes either way"))
            .emit();
        }
    }
}

/// A use of the channel.
enum Use<'a> {
    /// A send statement in a function literal started by `go`.
    GoroutineSend(SyntaxNode<'a>),
    /// A receive that is the communication of a case of a `select` of the function.
    SelectReceive(SyntaxNode<'a>),
}

fn classify<'a>(name: SyntaxNode<'a>, function: SyntaxNode<'a>) -> Option<Use<'a>> {
    let parent = name.parent()?;
    if parent.kind() == SEND_STMT && parent.first_child() == Some(name) {
        let literal = enclosing_function(parent).filter(|f| f.kind() == FUNC_LIT)?;
        // A send that is a case of a `select` has a way out; one in a loop is expected to
        // be received in a loop.
        if parent.parent().is_some_and(|p| p.kind() == COMM_CLAUSE) || in_loop(parent, literal) {
            return None;
        }
        let started = literal.parent().filter(|c| c.kind() == CALL_EXPR).and_then(SyntaxNode::parent);
        let outer = enclosing_function(literal);
        return (started.is_some_and(|s| s.kind() == GO_STMT) && outer == Some(function))
            .then_some(Use::GoroutineSend(parent));
    }
    if parent.kind() == UNARY_EXPR && parent.child_token(ARROW).is_some() {
        // `<-ch` as the communication itself, or as the value of `v := <-ch` there.
        let clause = parent.ancestors().take(4).find(|n| n.kind() == COMM_CLAUSE)?;
        let select = clause.parent().filter(|s| s.kind() == SELECT_STMT)?;
        let first = clause.children().next()?;
        let in_communication = first == parent || first.descendants().any(|d| d == parent);
        let once = enclosing_function(select) == Some(function) && !in_loop(select, function);
        return (in_communication && once).then_some(Use::SelectReceive(select));
    }
    None
}

/// Whether a node is inside a loop of the function it belongs to.
fn in_loop(node: SyntaxNode<'_>, function: SyntaxNode<'_>) -> bool {
    node.ancestors().take_while(|a| *a != function).any(|a| a.kind() == FOR_STMT)
}

/// Whether an expression is `make(chan T)` or `make(chan T, 0)`.
fn unbuffered(scopes: &Scopes<'_>, value: SyntaxNode<'_>) -> bool {
    let value = unparen(value);
    if !is_builtin_call(scopes, value, "make") {
        return false;
    }
    match arguments(value).as_slice() {
        [ty] => ty.kind() == CHAN_TYPE,
        [ty, size] => ty.kind() == CHAN_TYPE && int_value(*size) == Some(0),
        _ => false,
    }
}
