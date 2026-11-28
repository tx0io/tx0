use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_DECL, METHOD_DECL, TYPE_ARGS};

use crate::decl;
use crate::scope::type_child;

/// A class that implements `Comparable<Version>` must define `compareTo(Version)`. A
/// method `compareTo(String)` next to it is an overload that sorting and sorted collections
/// never call, since they go through the interface; usually it was meant to be the
/// implementation and the parameter type is wrong.
///
/// Reported is a `compareTo` with one parameter whose type is neither the type argument of
/// the class's `Comparable` nor `Object`.
pub(crate) struct CompareToOverload(RuleInfo);

impl CompareToOverload {
    pub(crate) fn new() -> Self {
        Self(info(
            "compare-to-wrong-type",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "compareTo takes another type than the class compares itself with, so Comparable never calls it",
        ))
    }
}

impl Default for CompareToOverload {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CompareToOverload {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let comparable = decl::supertypes(class).find(|t| decl::simple_name(*t) == Some(b"Comparable"));
            let Some(argument) = comparable
                .and_then(|t| t.child(TYPE_ARGS))
                .and_then(tx0_syntax::SyntaxNode::first_child)
                .and_then(decl::simple_name)
            else {
                continue;
            };
            for method in decl::members(class).filter(|m| m.kind() == METHOD_DECL) {
                if !decl::is_method(method, "compareTo", 1) {
                    continue;
                }
                let params = decl::parameters(method);
                let Some(ty) = type_child(params[0]).and_then(decl::simple_name) else { continue };
                if ty != argument && ty != b"Object" {
                    let node = method.child(tx0_java::kind::NAME).unwrap_or(method);
                    let expected = String::from_utf8_lossy(argument);
                    found.push((
                        node,
                        format!(
                            "this `compareTo` does not take `{expected}`, so `Comparable` never calls it"
                        ),
                    ));
                }
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
