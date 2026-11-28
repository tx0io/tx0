use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_TYPE, METHOD_DECL, NAME, PRIMITIVE_TYPE};

use crate::decl;

/// `TestNG` reads rows from a data provider that returns `Object[][]`, `Object[]`, or an
/// `Iterator` of either. A provider declared to return a `List`, a `String[]` or nothing
/// fails when the test runs.
///
/// Reported is a method marked `@DataProvider` that returns `void`, a primitive, `String`,
/// `List`, `Set` or `Collection`.
pub(crate) struct InvalidDataProviderType(RuleInfo);

impl InvalidDataProviderType {
    pub(crate) fn new() -> Self {
        Self(info(
            "invalid-data-provider-type",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a TestNG data provider returns a type TestNG cannot read rows from",
        ))
    }
}

impl Default for InvalidDataProviderType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InvalidDataProviderType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            if !decl::annotated(method, "DataProvider") {
                continue;
            }
            let Some(ty) = decl::return_type(method) else { continue };
            let invalid = ty.kind() == PRIMITIVE_TYPE
                || (ty.kind() == CLASS_TYPE
                    && matches!(decl::simple_name(ty), Some(b"String" | b"List" | b"Set" | b"Collection")));
            if invalid {
                found.push(method);
            }
        }
        for method in found {
            cx.report(method.child(NAME).unwrap_or(method), "TestNG cannot read rows from this return type")
                .emit();
        }
    }
}
