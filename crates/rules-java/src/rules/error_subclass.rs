use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_DECL, EXTENDS_CLAUSE};

use crate::decl;

/// `Error` and its subclasses signal problems a program should not try to handle, such as
/// running out of memory, as the documentation of `java.lang.Error` says. Application
/// failures that extend it slip past `catch (Exception e)` handlers and are mistaken for
/// failures of the runtime.
///
/// Reported is a class that extends `Error`.
pub(crate) struct ErrorSubclass(RuleInfo);

impl ErrorSubclass {
    pub(crate) fn new() -> Self {
        Self(info(
            "error-subclass",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a class extends Error, which is meant for failures of the virtual machine",
        ))
    }
}

impl Default for ErrorSubclass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErrorSubclass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let extends_error =
                class.child(EXTENDS_CLAUSE).into_iter().flat_map(tx0_syntax::SyntaxNode::children).any(|t| {
                    decl::simple_name(t) == Some(b"Error")
                        && t.child_tokens().filter(|x| tx0_java::kind::NAME_TOKENS.contains(x.kind())).count()
                            <= 3
                });
            if extends_error {
                found.push((
                    class.child(tx0_java::kind::NAME).unwrap_or(class),
                    "this class extends `Error`, which is meant for failures of the runtime",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
