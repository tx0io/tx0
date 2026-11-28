use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{EXCEPT_CLAUSE, STAR, TRY_STMT, TUPLE_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::exceptions::derives;
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `except OSError: ...` followed by `except FileNotFoundError: ...`: handlers are tried in
/// order, and the first one already catches every `FileNotFoundError`, so the second
/// never runs.
///
/// Only builtin exceptions are compared, by their place in Python's own hierarchy; for a
/// type of the project or of a library, the base classes are not known here. A type is
/// reported when an earlier handler of the same `try` names it or one of its bases.
pub(crate) struct ExceptShadowed(RuleInfo);

impl ExceptShadowed {
    pub(crate) fn new() -> Self {
        Self(info(
            "except-shadowed",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an exception type is already caught by an earlier `except` clause",
        ))
    }
}

impl Default for ExceptShadowed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExceptShadowed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[TRY_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(TRY_STMT) {
            let clauses: Vec<SyntaxNode<'_>> =
                stmt.children().filter(|c| c.kind() == EXCEPT_CLAUSE).collect();
            if clauses.len() < 2 || clauses.iter().any(|c| c.child_token(STAR).is_some()) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let mut earlier: Vec<&'static str> = Vec::new();
            for clause in clauses {
                let Some(types) = clause.first_child().filter(|t| t.kind() != tx0_python::kind::BLOCK) else {
                    continue;
                };
                let types = unparen(types);
                let items: Vec<SyntaxNode<'_>> =
                    if types.kind() == TUPLE_EXPR { types.children().collect() } else { vec![types] };
                let mut here = Vec::new();
                for item in items {
                    let Some(name) = scopes.builtin(unparen(item)) else { continue };
                    if let Some(by) = earlier.iter().find(|e| derives(name, e)) {
                        let message = if *by == name {
                            format!("`{name}` is already caught by an earlier clause")
                        } else {
                            format!("`{name}` is already caught by the earlier clause for `{by}`")
                        };
                        cx.report(item, message).note("this part of the handler never runs").emit();
                    }
                    here.push(name);
                }
                earlier.extend(here);
            }
        }
    }
}
