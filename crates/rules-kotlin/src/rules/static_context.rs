use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A property of a companion object, an object or the top level lives as long as the process.
/// When it holds an activity, a fragment, a view or a context other than the application's,
/// that object and everything it references can never be collected after the screen closes. A
/// weak reference, or the application context, avoids the leak.
///
/// Only Android's own classes count: a type imported from `android`, `androidx` or
/// `com.google.android`, or, not imported, `Context`, `View` and a class of the project
/// named as an activity or a fragment. Extension properties, getters
/// without a field, delegated properties, properties named for the application context and
/// test code are left alone.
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
        // Test code holds views and contexts of a test run that ends with the process.
        if cx.in_test_file() {
            return;
        }
        let imports = Imports::of(cx);
        for decl in cx.nodes_of(PROPERTY_DECL) {
            // An extension property, a getter without a field and a delegate store nothing here.
            if decl.child(RECEIVER_TYPE).is_some()
                || decl.child(PROPERTY_ACCESSOR).is_some_and(|a| text(a).trim_start().starts_with("get"))
                    && !text(decl).contains("field")
                || decl.child(PROPERTY_DELEGATE).is_some()
            {
                continue;
            }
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
            // The application context lives as long as the process anyway.
            let lower = text(decl).to_ascii_lowercase();
            if name == "Context" && (lower.contains("application") || lower.contains("appcontext")) {
                continue;
            }
            // Other classes named like views, such as a `CipherView` of a data model, keep no
            // screen: only Android's own classes count, or the plain `View` and `Activity`.
            let android = |q: &str| {
                q.starts_with("android.")
                    || q.starts_with("androidx.")
                    || q.starts_with("com.google.android.")
            };
            let known = match imports.names.get(name) {
                Some(q) => android(q),
                // A class of the project: its own activities and fragments, but not every
                // class whose name ends in `View`.
                None => {
                    matches!(name, "Context" | "Activity" | "View")
                        || name.ends_with("Activity")
                        || name.ends_with("Fragment")
                        || name.ends_with("View") && imports.stars.iter().any(|p| android(p))
                }
            };
            if !known {
                continue;
            }
            let Some(at) = decl.child(NAME) else { continue };
            cx.report(at, format!("`{}` keeps a `{name}` for the whole life of the process", text(at)))
                .note("hold a weak reference, or the application context")
                .emit();
        }
    }
}
