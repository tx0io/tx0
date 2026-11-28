use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BINARY_EXPR, PLUS, STRING_LIT, TSTRING};
use tx0_rule::{Context, Rule};

use crate::syntax::unparen;

use super::info;

/// A t-string (`t"..."`, Python 3.14) evaluates to a `Template`, not a `str`; `Template + str` and
/// `str + Template` are not defined. The template is processed into a string first, or the
/// plain text becomes part of the template.
pub(crate) struct TstringPlusStr(RuleInfo);

impl TstringPlusStr {
    pub(crate) fn new() -> Self {
        Self(info(
            "tstring-plus-str",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a t-string is concatenated with a plain string using `+`, which raises `TypeError`",
        ))
    }
}

impl Default for TstringPlusStr {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TstringPlusStr {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("t\"") && !cx.text().contains("t'") {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            if !expr.child_tokens().any(|t| t.kind() == PLUS) {
                continue;
            }
            let parts: Vec<_> = expr.children().map(unparen).collect();
            let [a, b] = parts.as_slice() else { continue };
            let template = |n: tx0_syntax::SyntaxNode<'_>| {
                n.kind() == STRING_LIT && n.children().any(|c| c.kind() == TSTRING)
            };
            let plain = |n: tx0_syntax::SyntaxNode<'_>| n.kind() == STRING_LIT && !template(n);
            if template(*a) && plain(*b) || plain(*a) && template(*b) {
                cx.report(expr, "a template and a string cannot be joined with `+`").emit();
            }
        }
    }
}
