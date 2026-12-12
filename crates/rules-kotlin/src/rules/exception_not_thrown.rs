use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `IllegalStateException("closed")` on a line of its own creates the exception and drops it:
/// the check it was meant to make does nothing. `throw` was forgotten.
///
/// A call of a function is not a construction: names the file declares with `fun`, such as a
/// `@Composable fun NetworkError()`, are left alone. Of the names that end in `Error`, only the
/// errors of the JVM and of Kotlin and classes the file declares count, since screens and
/// states such as `NetworkError()` are common functions and classes that throw nothing.
pub(crate) struct ExceptionNotThrown(RuleInfo);

impl ExceptionNotThrown {
    pub(crate) fn new() -> Self {
        Self(info(
            "exception-not-thrown",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an exception object is built and discarded, and nothing raises it",
        ))
    }
}

impl Default for ExceptionNotThrown {
    fn default() -> Self {
        Self::new()
    }
}

/// Errors of the JVM and of Kotlin.
const KNOWN_ERRORS: &[&str] = &[
    "AssertionError",
    "Error",
    "ExceptionInInitializerError",
    "IOError",
    "IllegalAccessError",
    "InternalError",
    "LinkageError",
    "NoClassDefFoundError",
    "NoSuchFieldError",
    "NoSuchMethodError",
    "NotImplementedError",
    "OutOfMemoryError",
    "StackOverflowError",
    "UnknownError",
    "VirtualMachineError",
];

/// Whether the text declares a function of this name: `fun Name(` or `fun <T> Name(`.
fn declared_function(text: &str, name: &str) -> bool {
    text.match_indices(name).any(|(at, _)| {
        let line = text[..at].rsplit('\n').next().unwrap_or_default().trim_end();
        text[at + name.len()..].trim_start().starts_with(['(', '<'])
            && (line.ends_with("fun") || line.ends_with('>') && line.contains("fun <"))
    })
}

/// Whether the text declares a class of this name.
fn declared_class(text: &str, name: &str) -> bool {
    text.match_indices(name).any(|(at, _)| {
        let before = text[..at].trim_end();
        before.ends_with("class")
            && text[at + name.len()..].starts_with(|c: char| !c.is_alphanumeric() && c != '_')
    })
}

impl Rule for ExceptionNotThrown {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut skipped: std::collections::HashMap<String, bool> = std::collections::HashMap::new();
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.callee.kind() != NAME_REF || !call.lambdas().is_empty() {
                continue;
            }
            let Some(name) = call.name() else { continue };
            let exception = name.starts_with(|c: char| c.is_ascii_uppercase())
                && (name.ends_with("Exception") || name.ends_with("Error"));
            if !exception || !call.is_statement() {
                continue;
            }
            // Each name is looked up in the text once.
            let skip = *skipped.entry(name.to_owned()).or_insert_with(|| {
                let text = cx.text();
                declared_function(text, name)
                    || name.ends_with("Error") && !KNOWN_ERRORS.contains(&name) && !declared_class(text, name)
            });
            if skip {
                continue;
            }
            cx.report(node, format!("`{name}` is created but not thrown")).note("add `throw`").emit();
        }
    }
}
