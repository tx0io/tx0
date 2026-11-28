use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, DECLARATOR, FIELD_DECL, NAME};

/// One logger per class keeps all of its messages under one name that can be turned up or
/// down together. A second logger usually comes from copied code.
///
/// Reported is every field of a type named `Logger` after the first in a class.
pub(crate) struct SeveralLoggers(RuleInfo);

impl SeveralLoggers {
    pub(crate) fn new() -> Self {
        Self(info(
            "several-loggers",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a class declares more than one logger, so its messages are split across categories for no clear reason",
        ))
    }
}

impl Default for SeveralLoggers {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SeveralLoggers {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let loggers: Vec<_> = crate::decl::members(class)
                .filter(|m| {
                    m.kind() == FIELD_DECL
                        && crate::scope::type_child(*m).and_then(crate::decl::simple_name) == Some(b"Logger")
                })
                .filter_map(|f| f.children().find(|d| d.kind() == DECLARATOR).and_then(|d| d.child(NAME)))
                .collect();
            found.extend(loggers.into_iter().skip(1));
        }
        for name in found {
            cx.report(name, "this class already declares a logger").emit();
        }
    }
}
