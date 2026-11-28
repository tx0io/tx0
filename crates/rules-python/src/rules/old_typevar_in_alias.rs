use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, MODULE, NAME, TYPE_ALIAS_STMT, TYPE_PARAMS};
use tx0_rule::{Context, Rule};

use crate::api::callee_last;

use super::info;

/// In `type Pair = tuple[T, T]`, an old-style `T = TypeVar("T")` is not a parameter of the
/// alias, and type checkers reject it or treat the alias as not generic. `type Pair[T] =
/// tuple[T, T]` declares the parameter.
pub(crate) struct OldTypevarInAlias(RuleInfo);

impl OldTypevarInAlias {
    pub(crate) fn new() -> Self {
        Self(info(
            "old-typevar-in-alias",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `type` statement uses a type variable made with `TypeVar` instead of declaring it in brackets",
        ))
    }
}

impl Default for OldTypevarInAlias {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OldTypevarInAlias {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("TypeVar") {
            return;
        }
        let mut variables: Vec<&[u8]> = Vec::new();
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            if stmt.parent().is_none_or(|p| p.kind() != MODULE) {
                continue;
            }
            let parts: Vec<_> = stmt.children().collect();
            if let [target, value] = parts.as_slice()
                && target.kind() == NAME
                && callee_last(*value) == Some(b"TypeVar")
            {
                variables.push(target.text());
            }
        }
        if variables.is_empty() {
            return;
        }
        for stmt in cx.nodes_of(TYPE_ALIAS_STMT) {
            let declared: Vec<&[u8]> = stmt
                .child(TYPE_PARAMS)
                .map(|p| {
                    p.children()
                        .filter_map(|t| {
                            t.child_token(tx0_python::kind::IDENT).map(tx0_syntax::SyntaxToken::text)
                        })
                        .collect()
                })
                .unwrap_or_default();
            let Some(value) = stmt.children().last() else { continue };
            if let Some(used) = value
                .descendants()
                .find(|n| n.kind() == NAME && variables.contains(&n.text()) && !declared.contains(&n.text()))
            {
                cx.report(used, "this `TypeVar` is not a parameter of the alias; declare it in brackets")
                    .emit();
            }
        }
    }
}
