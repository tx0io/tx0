use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, unparen};

/// `signal.Notify(c, os.Kill)`: the operating system stops or kills a process on `SIGKILL`
/// and `SIGSTOP` without telling it, so asking to be notified of them, or to ignore them,
/// has no effect, and cleanup that waits for them never runs.
///
/// Reported are the arguments `os.Kill`, `syscall.SIGKILL` and `syscall.SIGSTOP`, and the
/// same names of `golang.org/x/sys/unix`, given to `Notify`, `Ignore` or `Reset` of
/// `os/signal`, resolved through the imports.
pub(crate) struct UncatchableSignal(RuleInfo);

impl UncatchableSignal {
    pub(crate) fn new() -> Self {
        Self(info(
            "uncatchable-signal",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a program asks to handle `SIGKILL` or `SIGSTOP`, which never reach it",
        ))
    }
}

impl Default for UncatchableSignal {
    fn default() -> Self {
        Self::new()
    }
}

const SIGNALS: [(&[u8], &[u8]); 5] = [
    (b"os", b"Kill"),
    (b"syscall", b"SIGKILL"),
    (b"syscall", b"SIGSTOP"),
    (b"golang.org/x/sys/unix", b"SIGKILL"),
    (b"golang.org/x/sys/unix", b"SIGSTOP"),
];

impl Rule for UncatchableSignal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["os/signal"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"os/signal") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((b"os/signal", function)) = called(&scopes, call) else { continue };
            let skip = match function {
                b"Notify" => 1,
                b"Ignore" | b"Reset" => 0,
                _ => continue,
            };
            for arg in arguments(call).into_iter().skip(skip).map(unparen) {
                let Some(signal) = scopes.imported(arg) else { continue };
                if !SIGNALS.contains(&signal) {
                    continue;
                }
                let shown = cx.text_of(arg).to_owned();
                let function = String::from_utf8_lossy(function);
                cx.report(
                    arg,
                    format!("`{shown}` cannot be caught, so `signal.{function}` has no effect on it"),
                )
                .note("the system ends or stops the process on this signal without telling it")
                .emit();
            }
        }
    }
}
