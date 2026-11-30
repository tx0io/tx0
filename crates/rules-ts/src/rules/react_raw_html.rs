use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{CALL_EXPR, IDENT, JSX_ATTRIBUTE, JSX_EXPRESSION, NAME_REF, PROPERTY};

use super::{calls, info};
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::unparen;

/// React escapes everything it renders, except what is passed through
/// `dangerouslySetInnerHTML`, which is inserted as HTML. If any part of that HTML comes
/// from a user, a URL or a server response, it can run script in the page.
///
/// Reported are `dangerouslySetInnerHTML={{ __html: value }}` in JSX and the property
/// `dangerouslySetInnerHTML` in an object literal, when the value is neither a string
/// literal nor the result of a call whose name says it sanitizes or escapes, such as
/// `DOMPurify.sanitize(html)`, `escapeHtml(text)`, `esc(text)` or `safeHtml(text)`,
/// directly or through a local constant that holds one. The check cannot see what a
/// helper of another name does, so the message says what it cannot tell rather than that
/// nothing is escaped.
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
        let mut scopes = None;
        for object in objects {
            let Some(html) = calls::property(object, "__html") else { continue };
            if calls::string(html).is_some() || sanitized(html) {
                continue;
            }
            let value = unparen(html);
            if value.kind() == NAME_REF {
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                if let Target::Variable(var) = scopes.resolve(value) {
                    let mut bindings = scopes.bindings(var);
                    if let (Some(b), None) = (bindings.next(), bindings.next())
                        && b.kind == BindingKind::Const
                        && b.node.children().last().is_some_and(sanitized)
                    {
                        continue;
                    }
                }
            }
            cx.report(html, "this markup is inserted as HTML, and nothing here shows that it is escaped")
                .emit();
        }
    }
}

/// Whether an expression is a call whose name says it sanitizes or escapes markup.
fn sanitized(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == CALL_EXPR
        && calls::name(expr).is_some_and(|n| {
            let lower = n.to_ascii_lowercase();
            let inside = [&b"saniti"[..], b"escape", b"purify", b"clean"]
                .iter()
                .any(|w| lower.windows(w.len()).any(|x| x == *w));
            inside || words(n).any(|w| matches!(w.as_slice(), b"esc" | b"safe"))
        })
}

/// The words of a name in camel case or with underscores, in lower case: `safeQuote` gives
/// `safe` and `quote`.
fn words(name: &[u8]) -> impl Iterator<Item = Vec<u8>> + '_ {
    let mut out = Vec::new();
    let mut word = Vec::new();
    for &b in name {
        if b == b'_' || b == b'$' || (b.is_ascii_uppercase() && !word.is_empty()) {
            if !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
            if b == b'_' || b == b'$' {
                continue;
            }
        }
        word.push(b.to_ascii_lowercase());
    }
    if !word.is_empty() {
        out.push(word);
    }
    out.into_iter()
}
