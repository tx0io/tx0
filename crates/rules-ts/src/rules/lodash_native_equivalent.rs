use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NAME_REF};

use super::info;
use crate::syntax::{callee, member};

/// Arrays, objects and strings have methods for what `_.map`, `_.keys`, `_.includes` or
/// `_.trim` do, and they need no dependency. The library functions also accept `null` and
/// objects silently, which hides mistakes the built-ins would surface.
///
/// Reported are calls through `_`, `lodash` or `underscore` of functions with a direct
/// built-in counterpart, in files that import one of these libraries.
pub(crate) struct LodashNativeEquivalent(RuleInfo);

impl LodashNativeEquivalent {
    pub(crate) fn new() -> Self {
        Self(info(
            "lodash-native-equivalent",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a Lodash or Underscore function is called where a built-in method of the language does the same",
        ))
    }
}

impl Default for LodashNativeEquivalent {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LodashNativeEquivalent {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("lodash") && !text.contains("underscore") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((object, name)) = callee(call).and_then(member) else { continue };
            if object.kind() != NAME_REF || !matches!(object.text(), b"_" | b"lodash") {
                continue;
            }
            let native = match name {
                "forEach" | "each" => "`Array.prototype.forEach`",
                "map" => "`Array.prototype.map`",
                "filter" => "`Array.prototype.filter`",
                "reduce" => "`Array.prototype.reduce`",
                "some" => "`Array.prototype.some`",
                "every" => "`Array.prototype.every`",
                "find" => "`Array.prototype.find`",
                "findIndex" => "`Array.prototype.findIndex`",
                "includes" | "contains" => "`includes`",
                "indexOf" => "`Array.prototype.indexOf`",
                "concat" => "`Array.prototype.concat`",
                "fill" => "`Array.prototype.fill`",
                "keys" => "`Object.keys`",
                "values" => "`Object.values`",
                "entries" | "toPairs" => "`Object.entries`",
                "fromPairs" => "`Object.fromEntries`",
                "assign" | "extend" => "`Object.assign` or spread",
                "isArray" => "`Array.isArray`",
                "isNaN" => "`Number.isNaN`",
                "isInteger" => "`Number.isInteger`",
                "isFinite" => "`Number.isFinite`",
                "startsWith" => "`String.prototype.startsWith`",
                "endsWith" => "`String.prototype.endsWith`",
                "padStart" => "`String.prototype.padStart`",
                "padEnd" => "`String.prototype.padEnd`",
                "repeat" => "`String.prototype.repeat`",
                "trim" => "`String.prototype.trim`",
                "toUpper" => "`String.prototype.toUpperCase`",
                "toLower" => "`String.prototype.toLowerCase`",
                "flatten" => "`Array.prototype.flat`",
                "isNull" => "`=== null`",
                "isUndefined" => "`=== undefined`",
                _ => continue,
            };
            cx.report(call, format!("`_.{name}` does what {native} does without a library")).emit();
        }
    }
}
