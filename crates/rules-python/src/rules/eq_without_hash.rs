use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ARG_LIST, ASSIGN_STMT, BLOCK, CLASS_DEF, DECORATOR, FUNCTION_DEF, IDENT, NAME};
use tx0_rule::{Context, Rule, Triggers};

use crate::metrics::name_span;

use super::info;

/// A class that defines `__eq__` without `__hash__` gets `__hash__ = None`, and putting an
/// instance in a set or using it as a dict key raises `TypeError`. When instances are
/// immutable, a `__hash__` that hashes the compared fields makes them usable; when they are
/// mutable, writing `__hash__ = None` says that they are unhashable on purpose. Classes with
/// bases are not checked, since a base may define `__hash__` in a way that suits; neither
/// are dataclasses and other decorated classes.
pub(crate) struct EqWithoutHash(RuleInfo);

impl EqWithoutHash {
    pub(crate) fn new() -> Self {
        Self(info(
            "eq-without-hash",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a class defines `__eq__` but not `__hash__`, so its instances cannot be put in sets or used as dict keys",
        ))
    }
}

impl Default for EqWithoutHash {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EqWithoutHash {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_DEF) {
            if class.child(DECORATOR).is_some()
                || class.child(ARG_LIST).is_some_and(|a| a.children().any(|b| b.text() != b"object"))
            {
                continue;
            }
            let Some(body) = class.child(BLOCK) else { continue };
            let defines = |name: &[u8]| {
                body.children().any(|s| {
                    (s.kind() == FUNCTION_DEF && s.child_token(IDENT).is_some_and(|t| t.text() == name))
                        || (s.kind() == ASSIGN_STMT
                            && s.first_child().is_some_and(|t| t.kind() == NAME && t.text() == name))
                })
            };
            if defines(b"__eq__") && !defines(b"__hash__") {
                let span = name_span(class);
                cx.report_span(
                    span,
                    crate::symbol(class),
                    "this class defines `__eq__` without `__hash__`, so its instances are unhashable",
                )
                .emit();
            }
        }
    }
}
