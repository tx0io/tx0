use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_java::kind::{BLOCK, DO_STMT, FOR_STMT, FOREACH_STMT, IF_STMT, WHILE_STMT};
use tx0_rule::{Context, Rule, replace};
use tx0_syntax::SyntaxNode;

use super::info;

/// The body of an `if`, `else` or loop written without braces covers one statement only. A
/// line added under it later, indented like the body, still runs every time.
///
/// An `if` that directly follows `else` is part of an `else if` chain and needs no braces.
/// The fix puts the statement in braces.
pub(crate) struct MissingBraces(RuleInfo);

impl MissingBraces {
    pub(crate) fn new() -> Self {
        Self(info(
            "missing-braces",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the body of an `if`, `else` or loop is a single statement without braces",
        ))
    }
}

impl Default for MissingBraces {
    fn default() -> Self {
        Self::new()
    }
}

/// The body statements of a control statement.
fn bodies(stmt: SyntaxNode<'_>) -> Vec<(SyntaxNode<'_>, &'static str)> {
    let kind = stmt.kind();
    let mut children = stmt.children();
    if kind == IF_STMT {
        let then = children.nth(1);
        let otherwise = children.next().filter(|o| o.kind() != IF_STMT);
        then.map(|t| (t, "if")).into_iter().chain(otherwise.map(|o| (o, "else"))).collect()
    } else if kind == DO_STMT {
        children.next().map(|b| (b, "do")).into_iter().collect()
    } else {
        let word = if kind == WHILE_STMT { "while" } else { "for" };
        stmt.children().last().map(|b| (b, word)).into_iter().collect()
    }
}

impl Rule for MissingBraces {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in [IF_STMT, FOR_STMT, FOREACH_STMT, WHILE_STMT, DO_STMT] {
            for stmt in cx.nodes_of(kind) {
                for (body, word) in bodies(stmt) {
                    if body.kind() != BLOCK && body.kind() != tx0_java::kind::EMPTY_STMT {
                        found.push((body, word));
                    }
                }
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (body, word) in found {
            let text = cx.text_of(body).to_owned();
            cx.report(body, format!("the body of this `{word}` has no braces"))
                .fix(
                    Applicability::Safe,
                    "put the body in braces",
                    vec![replace(body, format!("{{ {text} }}"))],
                )
                .emit();
        }
    }
}
