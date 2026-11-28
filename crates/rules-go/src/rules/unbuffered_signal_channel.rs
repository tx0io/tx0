use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, CHAN_TYPE, NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Decl, Scopes, Target};
use crate::syntax::{arguments, int_value, is_builtin_call, unparen};

/// `c := make(chan os.Signal); signal.Notify(c, os.Interrupt)`: the `signal` package
/// does not block when it delivers a signal, so with no buffer a signal that arrives while
/// the program is not waiting in a receive is dropped. A buffer of one is enough for a
/// program that waits for one signal.
///
/// The channel must be a local variable that the same function declares with `make` of a
/// channel type and no size, or a size of the literal `0`, and passes to `Notify` of
/// `os/signal`, resolved through the imports of the file.
pub(crate) struct UnbufferedSignalChannel(RuleInfo);

impl UnbufferedSignalChannel {
    pub(crate) fn new() -> Self {
        Self(info(
            "unbuffered-signal-channel",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "`signal.Notify` is given a channel without a buffer, so signals that arrive while nobody receives are lost",
        ))
    }
}

impl Default for UnbufferedSignalChannel {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnbufferedSignalChannel {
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
            if crate::syntax::called(&scopes, call) != Some((b"os/signal", b"Notify")) {
                continue;
            }
            let Some(channel) = arguments(call).first().map(|c| unparen(*c)).filter(|c| c.kind() == NAME)
            else {
                continue;
            };
            let Target::Decl(Decl { value: Some(value), package_level: false, .. }) = scopes.resolve(channel)
            else {
                continue;
            };
            if !unbuffered_make(&scopes, value) {
                continue;
            }
            let name = String::from_utf8_lossy(channel.text()).into_owned();
            cx.report(
                channel,
                format!("`{name}` has no buffer, so a signal that arrives while nobody receives is lost"),
            )
            .label(value, "made without a buffer here")
            .note("give the channel a buffer, as in `make(chan os.Signal, 1)`")
            .emit();
        }
    }
}

/// Whether an expression is `make(chan T)` or `make(chan T, 0)`.
fn unbuffered_make(scopes: &Scopes<'_>, value: SyntaxNode<'_>) -> bool {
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
