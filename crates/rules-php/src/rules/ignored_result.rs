use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::EXPR_STMT;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, unparen};

/// `trim($name);` and `str_replace('a', 'b', $s);` as statements: these functions return a
/// new value and leave their arguments alone, so a call whose result is dropped does
/// nothing. The call was meant to be assigned, as `$name = trim($name);`.
pub(crate) struct IgnoredResult(RuleInfo);

impl IgnoredResult {
    pub(crate) fn new() -> Self {
        Self(info(
            "ignored-result",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the result of a function without side effects is dropped",
        ))
    }
}

/// Functions that only compute a result from their arguments.
const PURE: [&str; 46] = [
    "trim",
    "ltrim",
    "rtrim",
    "strtolower",
    "strtoupper",
    "ucfirst",
    "lcfirst",
    "ucwords",
    "str_replace",
    "str_ireplace",
    "substr",
    "mb_substr",
    "str_pad",
    "str_repeat",
    "strrev",
    "sprintf",
    "implode",
    "explode",
    "join",
    "array_merge",
    "array_merge_recursive",
    "array_slice",
    "array_reverse",
    "array_unique",
    "array_values",
    "array_keys",
    "array_flip",
    "array_combine",
    "array_diff",
    "array_intersect",
    "array_column",
    "array_fill",
    "array_pad",
    "array_replace",
    "htmlspecialchars",
    "htmlentities",
    "strip_tags",
    "addslashes",
    "nl2br",
    "number_format",
    "json_encode",
    "md5",
    "sha1",
    "intval",
    "strval",
    "abs",
];

impl Rule for IgnoredResult {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = stmt.first_child().map(unparen).and_then(Call::of) else { continue };
            if !PURE.contains(&call.name()) {
                continue;
            }
            let name = call.name().to_owned();
            cx.report(call.node, format!("the result of `{name}` is dropped"))
                .note(format!("`{name}` changes none of its arguments; assign or use what it returns"))
                .emit();
        }
    }
}
