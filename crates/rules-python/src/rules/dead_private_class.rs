use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CLASS_DEF, IDENT};
use tx0_rule::{Context, Rule};

use crate::metrics::name_span;
use crate::scope::{Scopes, Target};

use super::info;

/// A leading underscore marks a class as private to its module or class; when nothing in
/// the file refers to it, it is dead code left over from a refactoring. Modules that list it
/// in `__all__`, classes with decorators that may register them, and subclasses, which a
/// base can register when they are defined, are left alone.
pub(crate) struct DeadPrivateClass(RuleInfo);

impl DeadPrivateClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "dead-private-class",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a class whose name starts with an underscore is never used in its file",
        ))
    }
}

impl Default for DeadPrivateClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeadPrivateClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for class in cx.nodes_of(CLASS_DEF) {
            let Some(name) = class.child_token(IDENT) else { continue };
            let text = name.text();
            if class.child(tx0_python::kind::ARG_LIST).is_some_and(|a| a.first_child().is_some()) {
                continue;
            }
            if !text.starts_with(b"_")
                || text.starts_with(b"__")
                || class.children().any(|c| c.kind() == tx0_python::kind::DECORATOR)
            {
                continue;
            }
            let quoted = cx.text().matches(std::str::from_utf8(text).unwrap_or("\u{0}")).count() > 1;
            if quoted {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Target::Variable(var) = scopes.resolve_token(name) else { continue };
            if scopes.reads(var) == 0 {
                cx.report_span(
                    name_span(class),
                    crate::symbol(class),
                    "nothing in this file uses this private class",
                )
                .emit();
            }
        }
    }
}
