use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A property of a companion object, an object or the top level lives as long as the process.
/// When it holds an activity, a fragment, a view or a context other than the application's,
/// that object and everything it references can never be collected after the screen closes. A
/// weak reference, or the application context, avoids the leak.
pub(crate) struct StaticContext(RuleInfo);

impl StaticContext {
    pub(crate) fn new() -> Self {
        Self(info(
            "static-context-reference",
            Tier::Strict,
            Level::Warning,
            &["bug", "android"],
            "a `Context`, activity, fragment or view is kept in a static property, which leaks it",
        ))
    }
}

impl Default for StaticContext {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StaticContext {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(PROPERTY_DECL) {
            let Some(parent) = decl.parent() else { continue };
            let static_home = match parent.kind() {
                SOURCE_FILE => true,
                CLASS_BODY => parent.parent().is_some_and(|p| p.kind() == OBJECT_DECL),
                _ => false,
            };
            if !static_home {
                continue;
            }
            let Some(ty) = declared_type(decl) else { continue };
            let Some(name) = type_name(ty) else { continue };
            let leaky = name == "Context"
                || name == "Activity"
                || name.ends_with("Activity")
                || name.ends_with("Fragment")
                || name == "View"
                || name.ends_with("View") && name != "ViewModel";
            if !leaky {
                continue;
            }
            let Some(at) = decl.child(NAME) else { continue };
            cx.report(at, format!("`{}` keeps a `{name}` for the whole life of the process", text(at)))
                .note("hold a weak reference, or the application context")
                .emit();
        }
    }
}
