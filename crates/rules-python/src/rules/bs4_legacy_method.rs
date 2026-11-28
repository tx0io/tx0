use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_python::kind::{ATTRIBUTE_EXPR, CALL_EXPR, IDENT};
use tx0_rule::{Context, Rule};

use crate::api::imports_from;

use super::info;

/// Beautiful Soup 4 renamed the methods it inherited from version 3: `findAll` is `find_all`,
/// `findChildren` is `find_all` too, `findNext` is `find_next`, `getText` is `get_text` and so
/// on. The old names still work but warn, and may go. The fix uses the new name. Checked are
/// method calls in files that import `bs4`.
pub(crate) struct Bs4LegacyMethod(RuleInfo);

impl Bs4LegacyMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "bs4-legacy-method",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a Beautiful Soup method is called by its old camel-case name, which is deprecated",
        ))
    }
}

impl Default for Bs4LegacyMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for Bs4LegacyMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !imports_from(cx, "bs4") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(callee) = call.first_child().filter(|c| c.kind() == ATTRIBUTE_EXPR) else { continue };
            let Some(name) = callee.child_token(IDENT) else { continue };
            let Some(new) = renamed(name.text()) else { continue };
            let range = name.text_range();
            let edit = Edit { span: Span::new(range.start, range.end), replacement: new.to_owned() };
            cx.report(
                callee,
                format!("`{}` is a deprecated name of `{new}`", String::from_utf8_lossy(name.text())),
            )
            .fix(Applicability::Safe, format!("call `{new}`"), vec![edit])
            .emit();
        }
    }
}

/// The current name of a method that Beautiful Soup renamed.
fn renamed(old: &[u8]) -> Option<&'static str> {
    Some(match old {
        b"findAll" | b"findChildren" => "find_all",
        b"findChild" => "find",
        b"findNext" => "find_next",
        b"findAllNext" => "find_all_next",
        b"findPrevious" => "find_previous",
        b"findAllPrevious" => "find_all_previous",
        b"findNextSibling" => "find_next_sibling",
        b"findNextSiblings" => "find_next_siblings",
        b"findPreviousSibling" => "find_previous_sibling",
        b"findPreviousSiblings" => "find_previous_siblings",
        b"findParent" => "find_parent",
        b"findParents" => "find_parents",
        b"getText" => "get_text",
        _ => return None,
    })
}
