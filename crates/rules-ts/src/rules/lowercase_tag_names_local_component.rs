use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{JSX_OPENING_ELEMENT, JSX_SELF_CLOSING_ELEMENT};

use super::info;
use crate::jsx::tag_name;
use crate::scope::{BindingKind, Scopes, Target};

/// JSX renders a tag that starts with a lower-case letter as an HTML element named by the
/// string, whatever variable of that name is in scope. `<header />` next to a function
/// `header` renders an empty HTML `<header>` and never calls the function.
///
/// Reported are lower-case JSX tags without `.`, `-` or `:` whose name is a function or
/// class declared in the file, or a variable initialized with a function.
pub(crate) struct LowercaseTagNamesLocalComponent(RuleInfo);

impl LowercaseTagNamesLocalComponent {
    pub(crate) fn new() -> Self {
        Self(info(
            "lowercase-tag-names-local-component",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a JSX tag in lower case has the name of a component of the file, but renders an HTML element of that name",
        ))
    }
}

impl Default for LowercaseTagNamesLocalComponent {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LowercaseTagNamesLocalComponent {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains('<') {
            return;
        }
        let mut scopes = None;
        let tags: Vec<_> =
            cx.nodes_of(JSX_OPENING_ELEMENT).chain(cx.nodes_of(JSX_SELF_CLOSING_ELEMENT)).collect();
        for opening in tags {
            let element =
                if opening.kind() == JSX_OPENING_ELEMENT { opening.parent() } else { Some(opening) };
            let Some(name) = element.and_then(tag_name) else { continue };
            if !name.starts_with(|c: char| c.is_ascii_lowercase()) || name.contains(['.', '-', ':']) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Target::Variable(var) = scopes.resolve_name_at(opening, name.as_bytes()) else { continue };
            let component = scopes.bindings(var).any(|b| match b.kind {
                BindingKind::Function => super::react::returns_jsx(b.node),
                BindingKind::Class => super::react::is_class_component(b.node),
                BindingKind::Const | BindingKind::Let => {
                    b.node.children().last().map(crate::syntax::unparen).is_some_and(|v| react_function(v))
                }
                _ => false,
            });
            if component {
                cx.report(
                    opening,
                    format!("`<{name}>` renders an HTML element, not the function `{name}` of this file"),
                )
                .emit();
            }
        }
    }
}

fn react_function(value: tx0_syntax::SyntaxNode<'_>) -> bool {
    value.kind() == tx0_ts::kind::ARROW_FUNCTION && super::react::returns_jsx(value)
        || value.kind() == tx0_ts::kind::FUNCTION_EXPR && super::react::returns_jsx(value)
}
