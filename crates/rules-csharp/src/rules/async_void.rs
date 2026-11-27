use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{LOCAL_FUNCTION, METHOD_DECL, NAME, OVERRIDE_KW, PARAM, PARAM_LIST};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{has_modifier, has_word_modifier, name_text};
use crate::types::{type_child, type_text};

/// An exception that escapes an `async void` method is raised on the synchronization context
/// and usually ends the process; the caller cannot wait for the method to finish either.
/// `async Task` gives the caller both. Event handlers, which must return `void`, are left
/// alone: methods with two parameters whose second is an `EventArgs` or named `e` or `args`,
/// and overrides.
pub(crate) struct AsyncVoid(RuleInfo);

impl AsyncVoid {
    pub(crate) fn new() -> Self {
        Self(info(
            "async-void",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an `async` method returns `void`, so its caller cannot await it or see its exceptions",
        ))
    }
}

impl Default for AsyncVoid {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AsyncVoid {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(METHOD_DECL).chain(cx.nodes_of(LOCAL_FUNCTION)) {
            if !is_async(decl) || has_modifier(decl, OVERRIDE_KW) {
                continue;
            }
            if type_child(decl).map(type_text).as_deref() != Some("void") || handler_like(decl) {
                continue;
            }
            let name = name_text(decl);
            cx.report(decl.child(NAME).unwrap_or(decl), format!("`{name}` is `async void`"))
                .note("return `Task` so that callers can await it and see its exceptions")
                .emit();
        }
    }
}

/// Whether a member, local function or lambda is declared `async`.
fn is_async(decl: SyntaxNode<'_>) -> bool {
    has_word_modifier(decl, "async")
}

/// Whether a method has the shape of an event handler: `(object sender, SomeEventArgs e)`.
fn handler_like(decl: SyntaxNode<'_>) -> bool {
    let params: Vec<_> = decl
        .child(PARAM_LIST)
        .into_iter()
        .flat_map(tx0_syntax::SyntaxNode::children)
        .filter(|p| p.kind() == PARAM)
        .collect();
    let [_, second] = params.as_slice() else { return false };
    let ty = type_child(*second).map(type_text).unwrap_or_default();
    let name = name_text(*second);
    ty.ends_with("EventArgs") || ty.ends_with("Args") || name == "e" || name == "args"
}
