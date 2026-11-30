use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::TYPE_REF;

use super::info;
use crate::syntax::{recovered, simple_type_name};

/// `function parse(input: any)`, `data as any`: `any` turns type checking off for the value
/// and for everything computed from it, so mistakes that the compiler would catch pass
/// silently and spread. `unknown` keeps the checks and asks for a narrowing before use; in
/// Flow files, `mixed` does.
///
/// Every written `any` type is reported. Code at the edges of untyped libraries uses it on
/// purpose, which is why the rule is strict.
pub(crate) struct ExplicitAny(RuleInfo);

impl ExplicitAny {
    pub(crate) fn new() -> Self {
        Self(info(
            "explicit-any",
            Tier::All,
            Level::Warning,
            &["style"],
            "a type is written as `any`, which switches off type checking for the value",
        ))
    }
}

impl Default for ExplicitAny {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExplicitAny {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[TYPE_REF]).text(&["any"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Only the type `any` is looked at.
        let text = cx.text();
        if !text.contains("any") {
            return;
        }
        // In a Flow file the checked counterpart of `any` is `mixed`.
        let message = if cx.tree().language().name == "javascript" && tx0_ts::flow_pragma(text.as_bytes()) {
            "`any` switches off type checking here; `mixed` keeps it"
        } else {
            "`any` switches off type checking here; `unknown` keeps it"
        };
        for ty in cx.nodes_of(TYPE_REF) {
            if simple_type_name(ty) != Some("any") || recovered(ty) {
                continue;
            }
            cx.report(ty, message).emit();
        }
    }
}
