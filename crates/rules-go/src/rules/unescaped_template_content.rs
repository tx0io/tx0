use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `template.HTML(comment)`: `html/template` escapes every value it inserts, except values
/// of its types `HTML`, `JS`, `JSStr`, `URL`, `CSS`, `HTMLAttr` and `Srcset`, which it
/// trusts to be safe already. Converting text that comes from a request or a database
/// turns the escaping off for it, so markup or script in it runs in the page.
///
/// The conversion must be to one of those types of `html/template`, resolved through the
/// imports, and its operand must not be a constant string of the file.
pub(crate) struct UnescapedTemplateContent(RuleInfo);

impl UnescapedTemplateContent {
    pub(crate) fn new() -> Self {
        Self(info(
            "unescaped-template-content",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-79"],
            "a value computed at run time is marked as safe HTML, JavaScript or URL content for `html/template`",
        ))
    }
}

impl Default for UnescapedTemplateContent {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnescapedTemplateContent {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["html/template"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"html/template") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((b"html/template", ty)) = called(&scopes, call) else { continue };
            if !TRUSTED.iter().any(|t| t.as_bytes() == ty) {
                continue;
            }
            let [value] = arguments(call)[..] else { continue };
            if scopes.constant_string(value).is_some() {
                continue;
            }
            let ty = String::from_utf8_lossy(ty);
            cx.report(call, format!("`template.{ty}` turns off escaping for a value computed at run time"))
                .note("pass the plain value and let `html/template` escape it")
                .emit();
        }
    }
}

/// The types of `html/template` whose values are inserted without escaping.
const TRUSTED: [&str; 7] = ["CSS", "HTML", "HTMLAttr", "JS", "JSStr", "Srcset", "URL"];
