use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{IDENT, KEYWORD_ARG, PAREN_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_syntax::SyntaxNode;

use crate::api::{callee, callee_last, calls_named};

/// `datetime(2024, 5, 1, tzinfo=pytz.timezone("Europe/Berlin"))`: a `pytz` zone passed
/// as `tzinfo`, to `datetime`, `time` or a `replace` method, uses the zone's first entry in the time zone database, its local mean
/// time, which is off by minutes from the real offset (`+00:53` for Berlin). `pytz` zones
/// are meant to be applied with `zone.localize(naive)`; `zoneinfo.ZoneInfo` works as
/// `tzinfo` directly.
pub(crate) struct PytzTzinfoArgument(RuleInfo);

impl PytzTzinfoArgument {
    pub(crate) fn new() -> Self {
        Self(info(
            "pytz-tzinfo-argument",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `pytz` time zone is passed as `tzinfo`, which gives a wrong offset",
        ))
    }
}

impl Default for PytzTzinfoArgument {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PytzTzinfoArgument {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (zone, _) in calls_named(cx, &mut scopes, &["pytz.timezone"]) {
            let Some(arg) = outer(zone).filter(|a| a.kind() == KEYWORD_ARG) else { continue };
            if arg.child_token(IDENT).is_none_or(|t| t.text() != b"tzinfo") {
                continue;
            }
            let Some(call) = arg.parent().and_then(SyntaxNode::parent) else { continue };
            let Some(scopes) = scopes.as_ref() else { continue };
            let takes_zone = callee_last(call) == Some(b"replace".as_slice())
                || callee(scopes, call).is_some_and(|q| q == "datetime.datetime" || q == "datetime.time");
            if takes_zone {
                cx.report(
                    zone,
                    "a `pytz` zone as `tzinfo` uses its local mean time, which is off by minutes",
                )
                .note("use `zone.localize(...)`, or `zoneinfo.ZoneInfo`")
                .emit();
            }
        }
    }
}

/// The node that holds an expression, past any parentheses around it.
fn outer(expr: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut node = expr.parent()?;
    while node.kind() == PAREN_EXPR {
        node = node.parent()?;
    }
    Some(node)
}
