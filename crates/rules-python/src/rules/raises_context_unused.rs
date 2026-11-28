use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::EXPR_STMT;
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, calls_named};
use crate::syntax::unparen;

/// `pytest.raises(ValueError)` on a line of its own: called with only the exception type,
/// `pytest.raises` returns a context manager and checks nothing until it is used in a
/// `with` statement. As a statement it does nothing, and the test passes whether or not
/// the code raises.
///
/// Calls that also pass the function to call, the older form that checks at once, are
/// left alone.
pub(crate) struct RaisesContextUnused(RuleInfo);

impl RaisesContextUnused {
    pub(crate) fn new() -> Self {
        Self(info(
            "raises-context-unused",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`pytest.raises` is called as a statement, so it checks nothing",
        ))
    }
}

impl Default for RaisesContextUnused {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RaisesContextUnused {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["pytest.raises", "pytest.warns"]) {
            let Some(parent) = call.parent() else { continue };
            if parent.kind() != EXPR_STMT || parent.first_child().map(unparen) != Some(call) {
                continue;
            }
            let Some(args) = Args::of(call) else { continue };
            if args.positional.len() > 1 || args.unpacked {
                continue;
            }
            cx.report(
                call,
                "used as a statement, this checks nothing; the code under test belongs in a `with` block",
            )
            .emit();
        }
    }
}
