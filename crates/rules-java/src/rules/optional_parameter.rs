use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_TYPE, CONSTRUCTOR_DECL, METHOD_DECL, NAME_TOKENS, PARAM, PARAM_LIST};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::annotated;
use crate::scope::Scopes;

/// `Optional` is meant for return values that may be missing. As a parameter it gives
/// callers three cases to pass instead of two (`null`, empty, a value), and wraps every
/// argument. Overloads, or a nullable parameter, express the same more simply.
///
/// Methods marked `@Override` are left alone, since their parameters are not theirs to
/// choose.
pub(crate) struct OptionalParameter(RuleInfo);

impl OptionalParameter {
    pub(crate) fn new() -> Self {
        Self(info(
            "optional-in-signature",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a method or constructor takes an `Optional` parameter",
        ))
    }
}

impl Default for OptionalParameter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OptionalParameter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for kind in [METHOD_DECL, CONSTRUCTOR_DECL] {
            for method in cx.nodes_of(kind) {
                if annotated(method, &["Override"]) {
                    continue;
                }
                let Some(list) = method.child(PARAM_LIST) else { continue };
                for param in list.children().filter(|p| p.kind() == PARAM) {
                    let Some(ty) = param.child(CLASS_TYPE) else { continue };
                    let simple = ty.child_tokens().filter(|t| NAME_TOKENS.contains(t.kind())).last();
                    let optional = simple.is_some_and(|n| {
                        ["Optional", "OptionalInt", "OptionalLong", "OptionalDouble"].iter().any(|o| {
                            n.text() == o.as_bytes() && scopes.type_is(n.text(), &format!("java.util.{o}"))
                        })
                    });
                    if optional {
                        found.push(ty);
                    }
                }
            }
        }
        found.sort_by_key(|n| n.id());
        for ty in found {
            cx.report(ty, "this parameter is an `Optional`")
                .note("overloads, or a parameter that may be `null`, say the same with fewer cases")
                .emit();
        }
    }
}
