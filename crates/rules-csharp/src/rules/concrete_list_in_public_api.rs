use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{METHOD_DECL, NAME, OVERRIDE_KW, PARAM, PARAM_LIST, PROPERTY_DECL, PUBLIC_KW};
use tx0_rule::{Context, Rule};

use crate::syntax::{enclosing_type, has_modifier, name_text};
use crate::types::{type_child, type_text};

use super::info;

/// `List<T>` in a public signature is a promise to keep using exactly that type, and it
/// offers callers every mutating method. `IReadOnlyList<T>`, `IList<T>` or `Collection<T>`
/// leave room to change the implementation and to control changes. The rule reports public
/// methods of public types that return or take `List<T>`, and public properties of that type.
/// Overrides are left alone.
pub(crate) struct ConcreteListInPublicApi(RuleInfo);

impl ConcreteListInPublicApi {
    pub(crate) fn new() -> Self {
        Self(info(
            "concrete-list-in-public-api",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a public member exposes `List<T>`, which ties callers to one implementation and lets them change it freely",
        ))
    }
}

impl Default for ConcreteListInPublicApi {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConcreteListInPublicApi {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [METHOD_DECL, PROPERTY_DECL] {
            for decl in cx.nodes_of(kind) {
                if !has_modifier(decl, PUBLIC_KW)
                    || has_modifier(decl, OVERRIDE_KW)
                    || !enclosing_type(decl).is_some_and(|t| has_modifier(t, PUBLIC_KW))
                {
                    continue;
                }
                let returns = type_child(decl).map(type_text).is_some_and(|t| t.starts_with("List<"));
                let takes = decl
                    .child(PARAM_LIST)
                    .into_iter()
                    .flat_map(tx0_syntax::SyntaxNode::children)
                    .filter(|p| p.kind() == PARAM)
                    .any(|p| type_child(p).map(type_text).is_some_and(|t| t.starts_with("List<")));
                if returns || takes {
                    let name = name_text(decl);
                    cx.report(
                        decl.child(NAME).unwrap_or(decl),
                        format!("`{name}` exposes `List<T>` in its signature"),
                    )
                    .emit();
                }
            }
        }
    }
}
