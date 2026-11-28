use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    IDENT, JSX_ATTRIBUTE, JSX_EXPRESSION, JSX_OPENING_ELEMENT, JSX_SELF_CLOSING_ELEMENT,
    JSX_SPREAD_ATTRIBUTE, STRING,
};

use super::{calls, info};

/// A link with `target="_blank"` opens a page that, in older browsers and some embedded
/// views, gets a reference to the opening page through `window.opener` and can navigate
/// it to a look-alike, which is called tabnabbing. `rel="noopener"` or `rel="noreferrer"`
/// cuts that reference.
///
/// Reported are JSX `<a>` and `<area>` elements with `target="_blank"` and an `href` that
/// is an expression or an absolute URL, and with no `rel` that contains `noopener` or
/// `noreferrer`. Elements with spread attributes may set `rel` elsewhere and are left
/// alone. Current browsers imply `noopener` for such links, which is why this is a strict
/// rule.
pub(crate) struct LinkTargetBlank(RuleInfo);

impl LinkTargetBlank {
    pub(crate) fn new() -> Self {
        Self(info(
            "link-target-blank",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-1022"],
            "a link opens a new tab without `rel=\"noopener\"`",
        ))
    }
}

impl Default for LinkTargetBlank {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LinkTargetBlank {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tags: Vec<_> =
            cx.nodes_of(JSX_OPENING_ELEMENT).chain(cx.nodes_of(JSX_SELF_CLOSING_ELEMENT)).collect();
        for tag in tags {
            let name = tag.child_token(IDENT).map(tx0_syntax::SyntaxToken::text);
            if !matches!(name, Some(b"a" | b"area"))
                || tag.children().any(|c| c.kind() == JSX_SPREAD_ATTRIBUTE)
            {
                continue;
            }
            let Some(target) = attribute(tag, b"target") else { continue };
            if attribute_text(target).as_deref() != Some("_blank") {
                continue;
            }
            let external = attribute(tag, b"href").is_some_and(|href| match attribute_text(href) {
                Some(url) => {
                    url.starts_with("http://") || url.starts_with("https://") || url.starts_with("//")
                }
                None => href.child(JSX_EXPRESSION).is_some(),
            });
            let protected = attribute(tag, b"rel").is_some_and(|rel| match attribute_text(rel) {
                Some(text) => text.split_whitespace().any(|w| w == "noopener" || w == "noreferrer"),
                None => true,
            });
            if external && !protected {
                cx.report(target, "this link opens a new tab without `rel=\"noopener\"`").emit();
            }
        }
    }
}

/// The attribute of a JSX tag with the given name.
fn attribute<'a>(tag: SyntaxNode<'a>, name: &[u8]) -> Option<SyntaxNode<'a>> {
    tag.children()
        .filter(|a| a.kind() == JSX_ATTRIBUTE)
        .find(|a| a.first_token().is_some_and(|t| t.text() == name))
}

/// The value of a JSX attribute written as a string, or as a string literal in braces.
fn attribute_text(attribute: SyntaxNode<'_>) -> Option<String> {
    if let Some(token) = attribute.child_tokens().find(|t| t.kind() == STRING) {
        let text = String::from_utf8_lossy(token.text());
        return Some(text.trim_matches(['"', '\'']).to_owned());
    }
    attribute.child(JSX_EXPRESSION).and_then(tx0_syntax::SyntaxNode::first_child).and_then(calls::string)
}
