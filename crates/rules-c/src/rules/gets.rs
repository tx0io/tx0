use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::scope::Scopes;
use crate::syntax::Call;

/// `gets(buf)` reads a line of any length into a buffer of fixed size, so any input longer
/// than the buffer overwrites what follows it. No use of it is safe, and C11 removed it;
/// `fgets` takes the size of the buffer.
///
/// Only the C library's `gets` counts: a file that declares its own, or defines a macro of
/// the name, is left alone.
pub(crate) struct Gets(RuleInfo);

impl Gets {
    pub(crate) fn new() -> Self {
        Self(info(
            "gets",
            Tier::Strict,
            Level::Warning,
            &["bug", "security", "cwe-242"],
            "`gets` is called, which cannot limit what it writes",
        ))
    }
}

impl Default for Gets {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for Gets {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).text(&["gets"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("gets") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(tx0_c::kind::CALL_EXPR).filter_map(Call::of) {
            if call.name() != b"gets" || !library_function(&scopes, call.name()) {
                continue;
            }
            if call.arguments().is_none_or(|a| a.len() != 1) || !as_written(&scopes, call.node) {
                continue;
            }
            cx.report(call.callee, "`gets` cannot know the size of the buffer it fills")
                .note("any line longer than the buffer overwrites the memory after it; use `fgets` with the buffer's size")
                .emit();
        }
    }
}
