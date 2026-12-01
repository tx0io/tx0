use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `fmt.Errorf("%w: %w", errA, errB)` before Go 1.20: `Errorf` wraps one error only, and a
/// second `%w` is not supported, so the result says `%!w(...)` and `errors.Is` finds
/// neither error. Go 1.20 added wrapping several errors; with an older `go` line in
/// `go.mod`, the second error is formatted with `%v`, or joined with a helper.
///
/// Reported are calls of `fmt.Errorf` whose constant format has more than one `%w`, in a
/// module whose `go.mod` names a version before 1.20.
pub(crate) struct ErrorfMultipleWrap(RuleInfo);

impl ErrorfMultipleWrap {
    pub(crate) fn new() -> Self {
        Self(info(
            "errorf-multiple-wrap",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`fmt.Errorf` wraps more than one error in a module for a Go version that supports one",
        ))
    }
}

impl Default for ErrorfMultipleWrap {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErrorfMultipleWrap {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<tx0_rule::ProjectFile> {
        Some(crate::version::GO_MOD)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"fmt") || !cx.text_has("%w") || !crate::version::before(cx, 20) {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"fmt", b"Errorf")) {
                continue;
            }
            let Some(format) = arguments(call).first().and_then(|f| scopes.constant_string(*f)) else {
                continue;
            };
            let count = format.windows(2).filter(|w| *w == b"%w").count();
            if count > 1 {
                cx.report(call, format!("{count} errors are wrapped, but this Go version wraps one"))
                    .note("wrap one error and format the others with `%v`")
                    .emit();
            }
        }
    }
}
