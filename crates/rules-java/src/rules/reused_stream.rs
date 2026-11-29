use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    CLASS_TYPE, CONDITIONAL_EXPR, DECLARATOR, IF_STMT, LOCAL_VAR_DECL, METHOD_CALL, RETURN_STMT,
    SWITCH_BLOCK, THROW_STMT, TRY_STMT, VAR_TYPE,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::facts::changed_by;
use super::info;
use super::support::initializer;
use crate::decl;
use crate::scope::Scopes;
use crate::syntax::{Call, recovered, unparen};

/// A stream can be operated on once: after an operation has been applied, the stream is
/// used up, and a second operation throws an `IllegalStateException`, as the
/// `java.util.stream` documentation says. Keeping a stream in a variable and calling it
/// twice, as in `long n = s.count(); s.forEach(...)`, fails at the second call.
///
/// Reported is the second method call on a local variable declared as a `Stream`,
/// `IntStream`, `LongStream` or `DoubleStream`, or with `var` from a call of `stream()`,
/// that is never assigned again, when both calls run on the same path: they are not in
/// different branches of one `if`, `switch`, conditional expression or `try`, and the first
/// is not in a `return` or `throw` statement that ends the method before the second. `close`,
/// `parallel`, `sequential`, `isParallel` and `onClose` do not use a stream up.
pub(crate) struct ReusedStream(RuleInfo);

impl ReusedStream {
    pub(crate) fn new() -> Self {
        Self(info(
            "reused-stream",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a stream kept in a variable is operated on a second time, which throws",
        ))
    }
}

impl Default for ReusedStream {
    fn default() -> Self {
        Self::new()
    }
}

/// Methods that leave a stream usable: they change flags of the pipeline in place.
const KEEPS: [&str; 5] = ["close", "isParallel", "parallel", "sequential", "onClose"];

const STREAMS: [&str; 4] = [
    "java.util.stream.Stream",
    "java.util.stream.IntStream",
    "java.util.stream.LongStream",
    "java.util.stream.DoubleStream",
];

impl Rule for ReusedStream {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LOCAL_VAR_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for decl in cx.nodes_of(LOCAL_VAR_DECL) {
            let Some(ty) = crate::scope::type_child(decl) else { continue };
            let declared =
                ty.kind() == CLASS_TYPE && STREAMS.iter().any(|q| decl::names_type(&scopes, ty, q));
            for declarator in decl.children().filter(|c| c.kind() == DECLARATOR) {
                let inferred = ty.kind() == VAR_TYPE
                    && initializer(declarator)
                        .and_then(|i| Call::of(unparen(i)))
                        .is_some_and(|c| c.named("stream") && c.arg_count() == 0);
                if !declared && !inferred {
                    continue;
                }
                let Some(var) = scopes.variables().find(|v| v.node == declarator) else { continue };
                let mut uses = Vec::new();
                let mut reassigned = false;
                for reference in scopes.references(var) {
                    let name = reference.parent();
                    let Some(parent) = name.parent() else { continue };
                    if changed_by(parent) == Some(name) {
                        reassigned = true;
                    } else if parent.kind() == METHOD_CALL
                        && Call::of(parent)
                            .is_some_and(|c| c.receiver == Some(name) && !KEEPS.iter().any(|m| c.named(m)))
                    {
                        uses.push(parent);
                    }
                }
                if reassigned || uses.len() < 2 {
                    continue;
                }
                let (first, second) = (uses[0], uses[1]);
                if !exclusive(first, second) && !leaves(first, second) && !recovered(second) {
                    found.push((second, first));
                }
            }
        }
        for (second, first) in found {
            cx.report(second, "this stream was already operated on, so this call throws")
                .label(first, "first used here")
                .emit();
        }
    }
}

/// Whether the first use is in a `return` or `throw` statement that does not also hold the
/// second, so that the method has left by the time the second could run.
fn leaves(first: SyntaxNode<'_>, second: SyntaxNode<'_>) -> bool {
    first
        .ancestors()
        .find(|a| a.kind() == RETURN_STMT || a.kind() == THROW_STMT)
        .is_some_and(|stmt| !second.ancestors().any(|a| a == stmt))
}

/// Whether two nodes lie in different branches of one `if`, `switch`, conditional
/// expression or `try`.
fn exclusive(a: SyntaxNode<'_>, b: SyntaxNode<'_>) -> bool {
    let branching = [IF_STMT, CONDITIONAL_EXPR, SWITCH_BLOCK, TRY_STMT];
    for ancestor in b.ancestors().filter(|n| branching.contains(&n.kind())) {
        let child_of = |n: SyntaxNode<'_>| {
            std::iter::once(n)
                .chain(n.ancestors())
                .find(|x| x.parent() == Some(ancestor))
                .map(tx0_syntax::SyntaxNode::id)
        };
        if let (Some(x), Some(y)) = (child_of(a), child_of(b))
            && x != y
        {
            return true;
        }
    }
    false
}
