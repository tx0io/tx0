use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NAME_REF};

use super::info;
use crate::syntax::{callee, member};

/// jQuery's helpers predate the array, string and object methods of the language. The
/// built-ins do the same without the dependency and are what readers know today.
///
/// Reported are calls of `each`, `map`, `grep`, `trim`, `isArray`, `inArray`, `parseJSON`,
/// `extend`, `type`, `isFunction`, `now`, `proxy` and `merge` on `$` or `jQuery`.
pub(crate) struct JqueryUtilityCall(RuleInfo);

impl JqueryUtilityCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "jquery-utility-call",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a jQuery helper is called for what the language does built in, as `$.each`, `$.trim` or `$.isArray`",
        ))
    }
}

impl Default for JqueryUtilityCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JqueryUtilityCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("$.") && !cx.text().contains("jQuery.") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((object, name)) = callee(call).and_then(member) else { continue };
            if object.kind() != NAME_REF || !matches!(object.text(), b"$" | b"jQuery") {
                continue;
            }
            let native = match name {
                "each" => "`forEach` or `for...of`",
                "map" => "`Array.prototype.map`",
                "grep" => "`Array.prototype.filter`",
                "trim" => "`String.prototype.trim`",
                "isArray" => "`Array.isArray`",
                "inArray" => "`Array.prototype.indexOf`",
                "parseJSON" => "`JSON.parse`",
                "extend" => "`Object.assign` or spread",
                "type" => "`typeof`",
                "isFunction" => "`typeof x === \"function\"`",
                "now" => "`Date.now`",
                "proxy" => "`Function.prototype.bind`",
                "merge" => "`Array.prototype.push` with spread",
                _ => continue,
            };
            cx.report(call, format!("`$.{name}` does what {native} does built in")).emit();
        }
    }
}
