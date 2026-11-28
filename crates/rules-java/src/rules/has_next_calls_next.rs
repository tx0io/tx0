use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{METHOD_DECL, THIS_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{body, has_supertype, is_method, owner_type};
use crate::syntax::{Call, is_body};

/// `hasNext()` of an iterator that calls its own `next()` moves the iterator forward each
/// time someone asks whether there is more: every check skips an element.
///
/// Reported in classes that implement `Iterator` or `ListIterator` themselves, for calls of
/// `next()` without a receiver or on `this`.
pub(crate) struct HasNextCallsNext(RuleInfo);

impl HasNextCallsNext {
    pub(crate) fn new() -> Self {
        Self(info(
            "has-next-calls-next",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`hasNext()` of an iterator calls its own `next()`",
        ))
    }
}

impl Default for HasNextCallsNext {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HasNextCallsNext {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for method in cx.nodes_of(METHOD_DECL) {
            if !is_method(method, "hasNext", 0) {
                continue;
            }
            let Some(class) = owner_type(method) else { continue };
            if !has_supertype(class, "Iterator") && !has_supertype(class, "ListIterator") {
                continue;
            }
            let Some(block) = body(method) else { continue };
            for expr in block.descendants() {
                let Some(call) = Call::of(expr) else { continue };
                let own = call.receiver.is_none_or(|r| r.kind() == THIS_EXPR && r.first_child().is_none());
                if !call.named("next") || call.arg_count() != 0 || !own {
                    continue;
                }
                if expr.ancestors().take_while(|a| *a != block).any(is_body) {
                    continue;
                }
                cx.report(expr, "`hasNext()` calls `next()`, which moves the iterator forward")
                    .note("`hasNext()` must not change the position of the iterator")
                    .emit();
            }
        }
    }
}
