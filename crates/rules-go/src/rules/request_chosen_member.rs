use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::request::RequestValues;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, method_call};

/// `reflect.ValueOf(api).MethodByName(r.FormValue("action")).Call(nil)`: choosing a method
/// or field by a name from the request lets the client call any exported method of the
/// value, including ones never meant to be reachable from outside, or read any exported
/// field. A fixed map from accepted names to handlers keeps the choice in the program.
///
/// In files that import `reflect`, reported are calls of the methods `MethodByName` and
/// `FieldByName` whose argument is a request value of the handler, as described for the
/// request values of the pack, that the function does not check in a condition.
pub(crate) struct RequestChosenMember(RuleInfo);

impl RequestChosenMember {
    pub(crate) fn new() -> Self {
        Self(info(
            "request-chosen-member",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-470"],
            "a method or field is chosen by reflection with a name taken from an HTTP request",
        ))
    }
}

impl Default for RequestChosenMember {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RequestChosenMember {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["reflect"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"reflect") || !scope::imports(cx.tree(), b"net/http") {
            return;
        }
        let scopes = Scopes::of(cx);
        let values = RequestValues::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((_, method @ (b"MethodByName" | b"FieldByName"))) = method_call(call) else { continue };
            let args = arguments(call);
            let [name] = args.as_slice() else { continue };
            if !values.holds(&scopes, *name) {
                continue;
            }
            let method = String::from_utf8_lossy(method);
            cx.report(*name, format!("`{method}` is given a name taken from the request"))
                .note("map the accepted names to their handlers in the program instead")
                .emit();
        }
    }
}
