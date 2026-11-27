use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    BLOCK, DO_STMT, ELSE_KW, EMPTY_STMT, FOR_IN_STMT, FOR_OF_STMT, FOR_STMT, IF_STMT, WHILE_STMT,
};

use super::{info, shape};

/// A body without braces holds exactly one statement, which is easy to forget when a
/// second line is added with the same indentation: it then runs unconditionally. Braces
/// make the extent of the body explicit.
///
/// Reported are bodies of `if`, `else`, `for`, `while` and `do` that are not blocks; an
/// `else if` is a chain rather than a body and is left alone.
pub(crate) struct MissingBraces(RuleInfo);

impl MissingBraces {
    pub(crate) fn new() -> Self {
        Self(info(
            "missing-braces",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the body of a control statement is a single statement without braces",
        ))
    }
}

impl Default for MissingBraces {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MissingBraces {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut bodies: Vec<SyntaxNode<'_>> = Vec::new();
        for statement in cx.nodes_of(IF_STMT) {
            let parts: Vec<_> = statement.children().collect();
            bodies.extend(parts.get(1).copied());
            if statement.child_token(ELSE_KW).is_some() {
                bodies.extend(parts.get(2).copied().filter(|e| e.kind() != IF_STMT));
            }
        }
        let loops: Vec<_> = [FOR_STMT, FOR_IN_STMT, FOR_OF_STMT, WHILE_STMT]
            .iter()
            .flat_map(|k| cx.nodes_of(*k))
            .filter_map(|l| l.children().last())
            .collect();
        bodies.extend(loops);
        bodies.extend(cx.nodes_of(DO_STMT).filter_map(tx0_syntax::SyntaxNode::first_child));
        bodies.retain(|b| b.kind() != BLOCK && b.kind() != EMPTY_STMT);
        bodies.sort_by_key(|b| b.id().0);
        for body in bodies {
            let Some(first) = body.first_token() else { continue };
            cx.report_span(shape::span_of(first), crate::symbol(body), "this body has no braces").emit();
        }
    }
}
