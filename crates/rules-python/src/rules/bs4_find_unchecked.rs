use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ATTRIBUTE_EXPR, CALL_EXPR, SUBSCRIPT_EXPR};
use tx0_rule::{Context, Rule};

use crate::api::{imports_from, method_call};

use super::info;

/// `soup.find("title").text` raises `AttributeError` as soon as a page lacks the element, which
/// for scraped HTML happens sooner or later. The result is tested for `None` first. Checked
/// are attribute reads, calls and subscripts right on the call, in files that import `bs4`.
pub(crate) struct Bs4FindUnchecked(RuleInfo);

impl Bs4FindUnchecked {
    pub(crate) fn new() -> Self {
        Self(info(
            "bs4-find-unchecked",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the result of Beautiful Soup's `find` or `select_one` is used directly, though it is `None` when nothing matches",
        ))
    }
}

impl Default for Bs4FindUnchecked {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for Bs4FindUnchecked {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("find") && !cx.text().contains("select_one") || !imports_from(cx, "bs4") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((_, method)) = method_call(call) else { continue };
            if !matches!(
                method,
                b"find" | b"select_one" | b"find_parent" | b"find_next" | b"find_next_sibling"
            ) {
                continue;
            }
            let used = call.parent().is_some_and(|p| {
                (p.kind() == ATTRIBUTE_EXPR || p.kind() == SUBSCRIPT_EXPR) && p.first_child() == Some(call)
            });
            if used {
                cx.report(call, "this lookup gives `None` when nothing matches").emit();
            }
        }
    }
}
