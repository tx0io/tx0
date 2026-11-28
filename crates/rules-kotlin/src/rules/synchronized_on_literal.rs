use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// String literals are interned and small boxed numbers are cached, so
/// `synchronized("cache") { }` and `synchronized(1) { }` lock objects that any other code
/// using the same literal locks as well. A private `Any()` makes a lock no one else has.
pub(crate) struct SynchronizedOnLiteral(RuleInfo);

impl SynchronizedOnLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "lock-on-literal",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "`synchronized` locks a literal, an object that unrelated code may lock too",
        ))
    }
}

impl Default for SynchronizedOnLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SynchronizedOnLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("synchronized") || call.callee.kind() != NAME_REF || call.arg_count() != 1
            {
                continue;
            }
            let Some(lock) = call.args().first().map(|a| unparen(*a)) else { continue };
            let literal = string_value(lock).is_some()
                || is_literal(lock, &[INT_LITERAL, TRUE_KW, FALSE_KW, CHAR_LITERAL, FLOAT_LITERAL]);
            if !literal {
                continue;
            }
            cx.report(
                lock,
                format!("`{}` is shared with all code that uses the same literal", one_line(lock)),
            )
            .note("lock a private object, such as `private val lock = Any()`")
            .emit();
        }
    }
}
