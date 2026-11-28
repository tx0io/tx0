use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A `@param` tag that names no parameter is usually left over from a rename or a removed
/// parameter, and documents something that is not there. Type parameters and the
/// properties of a primary constructor count as parameters.
pub(crate) struct KdocUnknownParam(RuleInfo);

impl KdocUnknownParam {
    pub(crate) fn new() -> Self {
        Self(info(
            "documented-parameter-missing",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a documentation comment describes a `@param` that the function or class does not have",
        ))
    }
}

impl Default for KdocUnknownParam {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for KdocUnknownParam {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in
            cx.nodes_of(FUN_DECL).chain(cx.nodes_of(CLASS_DECL)).chain(cx.nodes_of(SECONDARY_CONSTRUCTOR))
        {
            let Some(first) = decl.first_token() else { continue };
            let Some(doc) = first.leading_trivia().filter(|p| p.kind() == DOC_COMMENT).last() else {
                continue;
            };
            let doc = std::str::from_utf8(doc.text()).unwrap_or("");
            if !doc.contains("@param") {
                continue;
            }
            let mut known: Vec<&str> = params(decl).iter().filter_map(|p| name_of(*p)).collect();
            if let Some(types) = decl.child(TYPE_PARAMS) {
                known.extend(types.children().filter_map(name_of));
            }
            let mut missing = Vec::new();
            for line in doc.lines() {
                let Some((_, rest)) = line.split_once("@param") else { continue };
                let word = rest.trim_start().trim_start_matches('[');
                let name: String = word.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                if !name.is_empty() && !known.iter().any(|k| k.trim_matches('`') == name) {
                    missing.push(name);
                }
            }
            let Some(at) = decl.child(NAME).or_else(|| decl.first_child()) else { continue };
            for name in missing {
                cx.report(
                    at,
                    format!("the documentation describes a parameter `{name}` that is not declared"),
                )
                .emit();
            }
        }
    }
}
