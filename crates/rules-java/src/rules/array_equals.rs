use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::METHOD_CALL;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, one_line, recovered};
use crate::types::{Type, names_class, type_of};

/// `a.equals(b)` on an array compares references, not elements, since arrays inherit
/// `equals` from `Object`: two arrays with the same elements are not equal.
/// `Arrays.equals(a, b)` compares elements. `Objects.equals(a, b)` with two arrays is the
/// same mistake.
///
/// Only receivers whose declared type is an array are reported. A variable of a type
/// parameter can hold an array too, but is usually not meant to.
pub(crate) struct ArrayEquals(RuleInfo);

impl ArrayEquals {
    pub(crate) fn new() -> Self {
        Self(info(
            "array-equals",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "arrays are compared with `equals`, which compares references",
        ))
    }
}

impl Default for ArrayEquals {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArrayEquals {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(expr) else { continue };
            if !call.named("equals") || recovered(expr) {
                continue;
            }
            let Some(receiver) = call.receiver else { continue };
            let array = match call.arg_count() {
                1 => (type_of(&scopes, receiver) == Some(Type::Array)).then_some(receiver),
                2 if names_class(&scopes, receiver, "java.util.Objects") => {
                    let all = call.arguments().all(|a| type_of(&scopes, a) == Some(Type::Array));
                    all.then(|| call.arguments().next()).flatten()
                }
                _ => None,
            };
            let Some(array) = array else { continue };
            let text = one_line(cx, array);
            cx.report(expr, format!("`{text}` is an array, whose `equals` compares references"))
                .note("`Arrays.equals` compares the elements")
                .emit();
        }
    }
}
