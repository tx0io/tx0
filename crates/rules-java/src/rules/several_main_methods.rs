use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{METHOD_DECL, NAME};

use super::local_types::TYPE_DECLS;

/// Since Java 25 a launcher can start a class through a `main` without parameters or a
/// `main` that is not static, picking one by fixed rules when there are several. A class
/// with two `main` methods leaves the reader to apply those rules to find out which runs.
///
/// Reported is every method named `main` of a class after the first.
pub(crate) struct SeveralMainMethods(RuleInfo);

impl SeveralMainMethods {
    pub(crate) fn new() -> Self {
        Self(info(
            "several-main-methods",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a class declares more than one method named `main`, so which one starts the program depends on the launcher's rules",
        ))
    }
}

impl Default for SeveralMainMethods {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SeveralMainMethods {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in TYPE_DECLS {
            for decl in cx.nodes_of(kind) {
                let mains = crate::decl::members(decl)
                    .filter(|m| m.kind() == METHOD_DECL && crate::decl::name(*m) == Some(b"main"));
                found.extend(mains.skip(1));
            }
        }
        found.sort_by_key(|n| n.id());
        for method in found {
            cx.report(method.child(NAME).unwrap_or(method), "this class already declares a `main` method")
                .emit();
        }
    }
}
