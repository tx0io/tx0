use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use crate::api::{imports_from, keyword, method_call};
use crate::syntax::string_value;

use super::info;

/// `find_all(class_="a b")` compares with the whole `class` attribute, so it misses elements
/// that have the same classes in another order or with others besides. A CSS selector such as
/// `select(".a.b")` matches elements that have all the classes.
pub(crate) struct Bs4ClassStringWithSpaces(RuleInfo);

impl Bs4ClassStringWithSpaces {
    pub(crate) fn new() -> Self {
        Self(info(
            "bs4-class-string-with-spaces",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "Beautiful Soup is asked for `class_` with several space-separated names, which matches only that exact attribute text",
        ))
    }
}

impl Default for Bs4ClassStringWithSpaces {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for Bs4ClassStringWithSpaces {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("class_") || !imports_from(cx, "bs4") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(method_call(call), Some((_, b"find" | b"find_all" | b"find_parent" | b"find_next")))
            {
                continue;
            }
            let Some(class) = keyword(call, b"class_") else { continue };
            if string_value(class).is_some_and(|v| v.value.trim_ascii().contains(&b' ')) {
                cx.report(class, "several classes in one string match only that exact attribute text").emit();
            }
        }
    }
}
