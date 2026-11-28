use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NEW_EXPR};

use super::info;
use crate::syntax::{arguments, string_constant};

/// Deprecated Node APIs are kept for compatibility but have known problems: `new Buffer(n)`
/// may return memory with old data in it, `url.parse` reads some URLs differently from
/// browsers, which has led to security issues, and `fs.exists` breaks the callback
/// convention. Their replacements are `Buffer.alloc` and `Buffer.from`, `new URL`, and
/// `fs.access` or `fs.existsSync`.
///
/// Reported are `new Buffer(...)` and `Buffer(...)`, `url.parse`, `fs.exists`, the `util.is...`
/// type checks, and `require` of `domain`, `punycode` and `sys`.
pub(crate) struct ObsoleteNodeCall(RuleInfo);

impl ObsoleteNodeCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "obsolete-node-call",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "code calls a Node API that Node has deprecated, such as `new Buffer()`, `url.parse` or `fs.exists`",
        ))
    }
}

impl Default for ObsoleteNodeCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ObsoleteNodeCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !(text.contains("Buffer")
            || text.contains("url.parse")
            || text.contains("exists")
            || text.contains("util.is")
            || text.contains("require"))
        {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR).chain(cx.nodes_of(NEW_EXPR)) {
            let Some(target) = crate::syntax::callee(call) else { continue };
            let message = match target.text() {
                b"Buffer" => {
                    "`Buffer()` is deprecated; `Buffer.alloc` and `Buffer.from` replace it".to_owned()
                }
                b"url.parse" => "`url.parse` is deprecated; `new URL` parses as browsers do".to_owned(),
                b"fs.exists" => {
                    "`fs.exists` is deprecated; `fs.access` or `fs.existsSync` replace it".to_owned()
                }
                b"util.isArray"
                | b"util.isBoolean"
                | b"util.isBuffer"
                | b"util.isDate"
                | b"util.isError"
                | b"util.isFunction"
                | b"util.isNull"
                | b"util.isNullOrUndefined"
                | b"util.isNumber"
                | b"util.isObject"
                | b"util.isPrimitive"
                | b"util.isRegExp"
                | b"util.isString"
                | b"util.isSymbol"
                | b"util.isUndefined" => {
                    format!("`{}` is deprecated", String::from_utf8_lossy(target.text()))
                }
                b"require" if call.kind() == CALL_EXPR => {
                    let module =
                        arguments(call).first().and_then(|a| string_constant(*a)).unwrap_or_default();
                    if !matches!(module.trim_start_matches("node:"), "domain" | "punycode" | "sys") {
                        continue;
                    }
                    format!("the module `{module}` is deprecated")
                }
                _ => continue,
            };
            cx.report(call, message).emit();
        }
    }
}
