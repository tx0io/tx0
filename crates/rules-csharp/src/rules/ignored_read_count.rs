use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{AWAIT_EXPR, EXPR_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::Call;

/// `stream.Read(buffer, 0, buffer.Length)` may read fewer bytes than asked for, and says how
/// many it read in its result. Ignoring it treats the rest of the buffer as data. Loop until
/// done, or use `ReadExactly`.
pub(crate) struct IgnoredReadCount(RuleInfo);

impl IgnoredReadCount {
    pub(crate) fn new() -> Self {
        Self(info(
            "ignored-read-count",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the number of bytes or characters a `Read` call returns is ignored",
        ))
    }
}

impl Default for IgnoredReadCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IgnoredReadCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(mut expr) = stmt.first_child() else { continue };
            if expr.kind() == AWAIT_EXPR {
                let Some(inner) = expr.first_child() else { continue };
                expr = inner;
                if let Some(call) = Call::of(expr).filter(|c| c.named("ConfigureAwait")) {
                    let Some(receiver) = call.receiver else { continue };
                    expr = receiver;
                }
            }
            let Some(call) = Call::of(expr) else { continue };
            if !(call.named("Read") || call.named("ReadAsync") || call.named("ReadBlock"))
                || call.arg_count() < 3
                || call.receiver.is_none()
            {
                continue;
            }
            let name = String::from_utf8_lossy(call.name.text()).into_owned();
            cx.report(
                call.node,
                format!("the count that `{name}` returns is ignored; it may read less than asked for"),
            )
            .note("loop until done, or use `ReadExactly`")
            .emit();
        }
    }
}
