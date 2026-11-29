use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::ANNOTATION;

use super::facts::{annotation_simple_name, annotation_value};

/// `@EnableWebSecurity(debug = true)` logs every request with its headers and session,
/// including credentials, and the Spring Security documentation says it must not be used
/// in production (CWE-489).
///
/// Reported is `@EnableWebSecurity` with `debug = true`.
pub(crate) struct SecurityDebugEnabled(RuleInfo);

impl SecurityDebugEnabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "security-debug-enabled",
            Tier::Default,
            Level::Error,
            &["security", "cwe-489"],
            "the debug mode of Spring Security is switched on",
        ))
    }
}

impl Default for SecurityDebugEnabled {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SecurityDebugEnabled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ANNOTATION])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "org.springframework") {
            return;
        }
        let mut found = Vec::new();
        for annotation in cx.nodes_of(ANNOTATION) {
            if annotation_simple_name(annotation) == Some(b"EnableWebSecurity")
                && annotation_value(annotation, "debug").is_some_and(|v| v.text() == b"true")
            {
                found.push((annotation, "this logs every request with its credentials and session"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
