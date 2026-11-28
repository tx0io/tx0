use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{CALL_EXPR, IDENT, JSX_ATTRIBUTE, JSX_EXPRESSION, PROPERTY};

use super::{calls, info};
use crate::syntax::unparen;

/// React escapes everything it renders, except what is passed through
/// `dangerouslySetInnerHTML`, which is inserted as HTML. If any part of that HTML comes
/// from a user, a URL or a server response, it can run script in the page.
///
/// Reported are `dangerouslySetInnerHTML={{ __html: value }}` in JSX and the property
/// `dangerouslySetInnerHTML` in an object literal, when the value is neither a string
/// literal nor the result of a call whose name says it sanitizes or escapes, such as
/// `DOMPurify.sanitize(html)`.
pub(crate) struct ReactRawHtml(RuleInfo);

impl ReactRawHtml {
    pub(crate) fn new() -> Self {
        Self(info(
            "react-raw-html",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-79"],
            "`dangerouslySetInnerHTML` is given markup that is not a literal",
        ))
    }
}

impl Default for ReactRawHtml {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReactRawHtml {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[JSX_ATTRIBUTE, PROPERTY])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut objects = Vec::new();
        for attribute in cx.nodes_of(JSX_ATTRIBUTE) {
            let named = attribute
                .first_token()
                .is_some_and(|t| t.kind() == IDENT && t.text() == b"dangerouslySetInnerHTML");
            if let Some(expr) = attribute.child(JSX_EXPRESSION).filter(|_| named) {
                objects.extend(expr.first_child());
            }
        }
        for property in cx.nodes_of(PROPERTY) {
            if calls::property_name(property).as_deref() == Some(b"dangerouslySetInnerHTML") {
                objects.extend(property.children().last());
            }
        }
        for object in objects {
            let Some(html) = calls::property(object, "__html") else { continue };
            if calls::string(html).is_none() && !sanitized(html) {
                cx.report(html, "this markup is inserted without escaping").emit();
            }
        }
    }
}

/// Whether an expression is a call whose name says it sanitizes or escapes markup.
fn sanitized(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == CALL_EXPR
        && calls::name(expr).is_some_and(|n| {
            let n = n.to_ascii_lowercase();
            [&b"saniti"[..], b"escape", b"purify", b"clean"]
                .iter()
                .any(|w| n.windows(w.len()).any(|x| x == *w))
        })
}
