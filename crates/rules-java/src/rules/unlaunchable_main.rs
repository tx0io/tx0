use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{METHOD_DECL, NAME, STATIC_KW};

use crate::decl;

/// The launcher starts a class through `static void main(String[])`, or since Java 25 a
/// `main` without parameters. A static `main` that returns a value, or takes something else
/// than an array of strings, compiles but is never called.
///
/// Reported is a static method named `main` with one parameter that is not `String[]` or
/// `String...`, or with that parameter and a return type other than `void`.
pub(crate) struct UnlaunchableMain(RuleInfo);

impl UnlaunchableMain {
    pub(crate) fn new() -> Self {
        Self(info(
            "unlaunchable-main",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a static method named `main` has a signature the launcher does not accept, so the class cannot be started through it",
        ))
    }
}

impl Default for UnlaunchableMain {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnlaunchableMain {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            if decl::name(method) != Some(b"main") || !decl::has_modifier(method, STATIC_KW) {
                continue;
            }
            let params = decl::parameters(method);
            let [param] = params.as_slice() else { continue };
            let text: Vec<u8> = param
                .tokens()
                .filter(|t| t.kind() != tx0_java::kind::IDENT || t.text() == b"String")
                .flat_map(|t| t.text().to_vec())
                .collect();
            let strings = param.tokens().any(|t| t.text() == b"String")
                && (text.windows(2).any(|w| w == b"[]") || text.windows(3).any(|w| w == b"..."));
            let typed = param.tokens().filter(|t| t.kind() == tx0_java::kind::IDENT).count() == 2;
            if !strings || !typed || !decl::returns_void(method) {
                found.push(method);
            }
        }
        for method in found {
            cx.report(
                method.child(NAME).unwrap_or(method),
                "the launcher cannot start the program through this `main`",
            )
            .emit();
        }
    }
}
