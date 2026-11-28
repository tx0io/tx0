use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CLASS_DECL, EQ2, METHOD_DECL, OPERATOR_DECL, OVERRIDE_KW, STRUCT_DECL};
use tx0_rule::{Context, Rule};

use crate::syntax::{has_modifier, members, name, name_text, report_token};

use super::info;

/// Code that compares with `==` and code that compares with `Equals`, such as collections
/// and LINQ, should agree on what is equal. A type that defines `operator ==` but keeps the
/// inherited `Equals` makes a list's `Contains` and a direct comparison give different
/// answers for the same two objects.
pub(crate) struct EqualityOperatorWithoutEquals(RuleInfo);

impl EqualityOperatorWithoutEquals {
    pub(crate) fn new() -> Self {
        Self(info(
            "equality-operator-without-equals",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a type defines `==` but does not override `Equals`, so the two kinds of equality disagree",
        ))
    }
}

impl Default for EqualityOperatorWithoutEquals {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EqualityOperatorWithoutEquals {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["operator"]) {
            return;
        }
        for kind in [CLASS_DECL, STRUCT_DECL] {
            for ty in cx.nodes_of(kind) {
                let Some(op) = members(ty)
                    .find(|m| m.kind() == OPERATOR_DECL && m.child_tokens().any(|t| t.kind() == EQ2))
                else {
                    continue;
                };
                let equals = members(ty).any(|m| {
                    m.kind() == METHOD_DECL && has_modifier(m, OVERRIDE_KW) && name(m) == Some(b"Equals")
                });
                if equals {
                    continue;
                }
                let Some(token) = op.child_tokens().find(|t| t.kind() == EQ2) else { continue };
                let type_name = name_text(ty);
                report_token(
                    cx,
                    token,
                    op,
                    format!("`{type_name}` defines `==` but does not override `Equals`"),
                )
                .emit();
            }
        }
    }
}
