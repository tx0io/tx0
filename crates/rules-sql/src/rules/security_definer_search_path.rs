use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{CREATE_FUNCTION_STMT, CREATE_PROCEDURE_STMT, ROUTINE_OPTION};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{dialect, routine_name};

/// A PostgreSQL `SECURITY DEFINER` function runs with the rights of its owner but finds
/// tables, functions and operators through the caller's `search_path`. A caller who can
/// create objects in a schema early on the path can make the function run their code with
/// the owner's rights. `SET search_path` on the function fixes the path.
pub(crate) struct SecurityDefinerSearchPath(RuleInfo);

impl SecurityDefinerSearchPath {
    pub(crate) fn new() -> Self {
        Self(info(
            "security-definer-search-path",
            Tier::Recommended,
            Level::Error,
            &["security", "cwe-426"],
            "a PostgreSQL `SECURITY DEFINER` routine does not set its own `search_path`",
        ))
    }
}

impl Default for SecurityDefinerSearchPath {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SecurityDefinerSearchPath {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::Postgres {
            return;
        }
        let routines: Vec<SyntaxNode<'_>> =
            cx.nodes_of(CREATE_FUNCTION_STMT).chain(cx.nodes_of(CREATE_PROCEDURE_STMT)).collect();
        for routine in routines {
            let options: String = routine
                .children()
                .filter(|c| c.kind() == ROUTINE_OPTION)
                .map(|o| cx.text_of(o).to_ascii_lowercase())
                .collect::<Vec<_>>()
                .join(" ");
            let words: Vec<&str> = options.split_whitespace().collect();
            let definer = words.windows(2).any(|w| w == ["security", "definer"]);
            let path = words.iter().any(|w| w.starts_with("search_path"));
            if definer && !path {
                let Some((name, at)) = routine_name(routine) else { continue };
                super::report(
                    cx,
                    at,
                    format!("`{name}` runs with its owner's rights but searches the caller's path"),
                )
                .note("add `SET search_path = ...` to the definition")
                .emit();
            }
        }
    }
}
