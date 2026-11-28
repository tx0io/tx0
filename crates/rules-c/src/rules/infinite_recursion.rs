use tx0_config::{Level, RuleInfo, Tier};
use tx0_ir::{BlockId, Body, Callee, Inst, Span, Terminator};
use tx0_rule::{Context, Rule};

use super::info;
use crate::flow::Flow;
use crate::scope::Scopes;

/// A function that calls itself on every path before it could return: each call makes
/// another, until the stack overflows.
///
/// ```c
/// int count(struct node *n)
/// {
///     return count(n) + 1;   // meant count(n->next), and a test for NULL
/// }
/// ```
///
/// The rule follows each function through the shared IR from its start. A path ends at a
/// call of the function itself with as many arguments as it has parameters; the function
/// is reported if some path gets to such a call
/// and none gets to a `return` or to a call that does not return, such as `exit`. In the
/// file as written, a function whose name is also a macro of the file is left alone, since
/// the call may be the macro's.
pub(crate) struct InfiniteRecursion(RuleInfo);

impl InfiniteRecursion {
    pub(crate) fn new() -> Self {
        Self(info(
            "infinite-recursion",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-674"],
            "a function calls itself on every path, so it never returns",
        ))
    }
}

impl Default for InfiniteRecursion {
    fn default() -> Self {
        Self::new()
    }
}

/// The first call of the body's own function on a path, if every path from the start gets
/// to one before it can leave the function.
fn recursion(body: &Body) -> Option<Span> {
    let own = &*body.func.path;
    if own.is_empty() || own.contains('.') {
        return None;
    }
    let mut seen = vec![false; body.blocks.len()];
    let mut stack = vec![BlockId::ENTRY];
    let mut first: Option<Span> = None;
    while let Some(id) = stack.pop() {
        if std::mem::replace(&mut seen[id.index()], true) {
            continue;
        }
        let block = body.block(id);
        // A call with as many arguments as the function has parameters; another count is
        // not a call of this function, as in C++ headers with overloads.
        let params = body.params.len();
        let call = body.insts_of(id).iter().zip(body.spans_of(id)).find(|(inst, _)| {
            matches!(inst, Inst::Call(call) if call.args.len() == params
                && matches!(call.callee, Callee::Static(sym) if body.symbol(sym) == own))
        });
        if let Some((_, span)) = call {
            if first.is_none_or(|f| span.start < f.start) {
                first = Some(*span);
            }
            continue;
        }
        if matches!(block.term, Terminator::Return(_) | Terminator::Throw(_) | Terminator::Unreachable) {
            return None;
        }
        stack.extend(block.term.successors());
    }
    first
}

impl Rule for InfiniteRecursion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for body in flow.bodies() {
            if !flow.is_expanded() && scopes.is_macro(body.func.path.as_bytes()) {
                continue;
            }
            if let Some(span) = recursion(body) {
                found.push((span, body.func.path.to_string()));
            }
        }
        for (span, name) in found {
            let message = format!("`{name}` calls itself on every path, so it never returns");
            flow.emit(cx, span, message, None, "each call makes another until the stack overflows");
        }
    }
}
