use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::CALL_EXPR;

use super::{calls, info};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `JSON.parse(JSON.stringify(value))` copies an object by printing and reparsing it,
/// which loses dates, `undefined`, maps, sets and anything else JSON cannot hold, and
/// throws on cycles. `structuredClone(value)` copies those and says what is meant.
///
/// Reported are calls of `JSON.parse` on the global `JSON` whose only argument is a call of
/// `JSON.stringify` with one argument.
pub(crate) struct JsonDeepClone(RuleInfo);

impl JsonDeepClone {
    pub(crate) fn new() -> Self {
        Self(info(
            "json-deep-clone",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an object is copied by printing it as JSON and parsing it again",
        ))
    }
}

impl Default for JsonDeepClone {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JsonDeepClone {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR]).tokens(&["parse"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let on_json = |call| calls::receiver(call).is_some_and(|r| scopes.global(r) == Some("JSON"));
        for parse in calls::named(cx, &["parse"]) {
            let args = calls::args(parse);
            let [inner] = args.as_slice() else { continue };
            let inner = unparen(*inner);
            let copies = on_json(parse)
                && inner.kind() == CALL_EXPR
                && calls::name(inner) == Some(b"stringify")
                && on_json(inner)
                && calls::args(inner).len() == 1;
            if copies {
                cx.report(
                    parse,
                    "this copies through JSON, which drops what JSON cannot hold; use `structuredClone`",
                )
                .emit();
            }
        }
    }
}
