use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{CONSTRUCTOR_KW, METHOD_SIGNATURE, OBJECT_TYPE};

use super::info;
use crate::syntax::recovered;

/// `interface Shape { constructor(size: number): Shape; }`: in an interface or object type,
/// `constructor` is an ordinary method named "constructor", not a description of how
/// instances are made. A class implementing the interface would need a method of that
/// name. A construct signature, `new (size: number): Shape`, describes what `new` accepts.
/// Files marked `@flow`, where `declare class` bodies use `constructor` as in classes, are
/// left alone.
pub(crate) struct InterfaceConstructorMethod(RuleInfo);

impl InterfaceConstructorMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "interface-constructor-method",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an interface declares a method named `constructor` where a `new` signature was meant",
        ))
    }
}

impl Default for InterfaceConstructorMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InterfaceConstructorMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_SIGNATURE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for method in cx.nodes_of(METHOD_SIGNATURE) {
            let named = method.first_token().is_some_and(|t| t.kind() == CONSTRUCTOR_KW);
            let in_object_type = method.parent().is_some_and(|p| p.kind() == OBJECT_TYPE);
            if !named || !in_object_type || crate::syntax::flow_file(cx.text()) || recovered(method) {
                continue;
            }
            cx.report(
                method,
                "`constructor` here is a method name; a construct signature is written `new (...)`",
            )
            .emit();
        }
    }
}
