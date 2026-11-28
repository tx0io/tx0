use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{METHOD_DECL, STATIC_KW, THROWS_CLAUSE};

/// An exception that leaves `main` stops the program with a stack trace on the console and
/// exit status 1, with no message for the user and no cleanup. Catching it in `main` lets
/// the program report it and exit with a status of its choice.
///
/// Reported is a `throws` clause of a `static void main(String[])`.
pub(crate) struct MainThrows(RuleInfo);

impl MainThrows {
    pub(crate) fn new() -> Self {
        Self(info(
            "main-throws",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "the `main` method declares exceptions, so failures end the program with a raw stack trace instead of being handled",
        ))
    }
}

impl Default for MainThrows {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MainThrows {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            if !crate::decl::is_method(method, "main", 1)
                || !crate::decl::has_modifier(method, STATIC_KW)
                || !crate::decl::returns_void(method)
            {
                continue;
            }
            if let Some(throws) = method.child(THROWS_CLAUSE) {
                found.push(throws);
            }
        }
        for throws in found {
            cx.report(throws, "exceptions leave `main` as a raw stack trace").emit();
        }
    }
}
