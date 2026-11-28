use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ATTRIBUTE, CLASS_DECL, NAME, PROPERTY_DECL};
use tx0_rule::{Context, Rule};

use crate::syntax::{members, name_text, uses_namespace};

use super::info;

/// `CaptureUnmatchedValues = true` collects every attribute that matches no other parameter.
/// Only one parameter of a component may do so; with two, the renderer throws when the
/// component is used.
pub(crate) struct SeveralUnmatchedValueParameters(RuleInfo);

impl SeveralUnmatchedValueParameters {
    pub(crate) fn new() -> Self {
        Self(info(
            "several-unmatched-value-parameters",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a Blazor component declares more than one parameter that captures unmatched values",
        ))
    }
}

impl Default for SeveralUnmatchedValueParameters {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SeveralUnmatchedValueParameters {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["CaptureUnmatchedValues"]) {
            return;
        }
        if !uses_namespace(cx, "Microsoft.AspNetCore.Components") {
            return;
        }
        for class in cx.nodes_of(CLASS_DECL) {
            let capturing: Vec<_> = members(class)
                .filter(|m| m.kind() == PROPERTY_DECL)
                .filter(|p| {
                    p.descendants().any(|a| {
                        a.kind() == ATTRIBUTE
                            && a.text().windows(22).any(|w| w == b"CaptureUnmatchedValues")
                            && a.text().windows(4).any(|w| w == b"true")
                    })
                })
                .collect();
            for extra in capturing.iter().skip(1) {
                let name = name_text(*extra);
                cx.report(
                    extra.child(NAME).unwrap_or(*extra),
                    format!("`{name}` is a second parameter that captures unmatched values"),
                )
                .emit();
            }
        }
    }
}
