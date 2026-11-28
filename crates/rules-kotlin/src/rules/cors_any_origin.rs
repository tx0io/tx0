use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `anyHost()` in Ktor's CORS plugin, or an `Access-Control-Allow-Origin: *` header, lets
/// scripts of every site call the server from a visitor's browser and read the answers. An
/// explicit list of the origins that need access is the usual setting.
pub(crate) struct CorsAnyOrigin(RuleInfo);

impl CorsAnyOrigin {
    pub(crate) fn new() -> Self {
        Self(info(
            "cors-allows-any-origin",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-942"],
            "cross-origin requests are allowed from every origin",
        ))
    }
}

impl Default for CorsAnyOrigin {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CorsAnyOrigin {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let any = match call.name() {
                Some("anyHost") => call.arg_count() == 0,
                Some("header" | "addHeader" | "setHeader" | "append") => {
                    call.args().len() == 2
                        && call.args().first().is_some_and(|a| {
                            string_value(*a)
                                .is_some_and(|v| v.eq_ignore_ascii_case("Access-Control-Allow-Origin"))
                                || names(*a, "HttpHeaders.AccessControlAllowOrigin")
                        })
                        && call.args().get(1).is_some_and(|v| string_value(*v) == Some("*"))
                }
                _ => false,
            };
            if !any {
                continue;
            }
            cx.report(node, "every origin may send cross-origin requests and read the responses")
                .note("allow the origins that need access by name")
                .emit();
        }
    }
}
