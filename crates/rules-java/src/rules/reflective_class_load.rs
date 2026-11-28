use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::strings::is_constant_text;
use crate::syntax::calls_named;
use crate::types::names_class;

/// `Class.forName(name)` and `loader.loadClass(name)` with a name computed at run time load
/// whatever class the name says. When the name comes from outside, it can pick a class the
/// program never meant to load, whose static initializer then runs (CWE-470). A fixed map
/// from accepted names to classes keeps the choice under control.
///
/// Reported are calls whose class name is not a string literal; in the strict tier, since
/// plugin systems do this on purpose.
pub(crate) struct ReflectiveClassLoad(RuleInfo);

impl ReflectiveClassLoad {
    pub(crate) fn new() -> Self {
        Self(info(
            "reflective-class-load",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-470"],
            "a class is loaded by a name computed at run time",
        ))
    }
}

impl Default for ReflectiveClassLoad {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReflectiveClassLoad {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["forName", "loadClass"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for (expr, call) in calls_named(cx, &["forName", "loadClass"]) {
            let Some(receiver) = call.receiver else { continue };
            let loads = (call.named("forName") && names_class(&scopes, receiver, "java.lang.Class"))
                || call.named("loadClass");
            let Some(name) = call.arguments().next() else { continue };
            if !loads || is_constant_text(name) {
                continue;
            }
            cx.report(expr, "the class to load is chosen at run time")
                .note("map accepted names to classes instead of loading any name")
                .emit();
        }
    }
}
