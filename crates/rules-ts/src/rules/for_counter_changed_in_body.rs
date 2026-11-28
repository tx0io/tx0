use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{Element, SyntaxNode};
use tx0_ts::kind::{
    ASSIGN_EXPR, FOR_STMT, MINUS2, NAME_REF, PLUS2, POSTFIX_EXPR, PREFIX_EXPR, SEMICOLON, SEQUENCE_EXPR,
};

use super::{info, shape};
use crate::scope::{Scopes, Target};
use crate::syntax::{in_nested_function, unparen};

/// A `for` loop that steps its counter in its head and changes it again in its body has
/// two places that decide how it advances. A reader of the head is misled about which
/// iterations run, and an off-by-one is easy to introduce.
///
/// The counters are the variables that the update clause of the head assigns, increments
/// or decrements. A write to one of them in the body is reported, unless it is inside a
/// function defined in the body, which may run later.
pub(crate) struct ForCounterChangedInBody(RuleInfo);

impl ForCounterChangedInBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "for-counter-changed-in-body",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "the body of a for loop assigns the counter that its head steps",
        ))
    }
}

impl Default for ForCounterChangedInBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ForCounterChangedInBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for statement in cx.nodes_of(FOR_STMT) {
            let Some(update) = update_clause(statement) else { continue };
            let Some(body) = statement.children().last().filter(|b| *b != update) else { continue };
            let range = body.text_range();
            for counter in counters(update) {
                let Target::Variable(var) = scopes.resolve(counter) else { continue };
                for reference in scopes.references(var).filter(|r| r.access.writes()) {
                    let at = reference.token.text_range().start;
                    if at >= range.start
                        && at < range.end
                        && !in_nested_function(reference.token.parent(), body)
                    {
                        found.push(reference.token);
                    }
                }
            }
        }
        found.sort_by_key(|t| t.text_range().start);
        found.dedup();
        for token in found {
            let message = format!(
                "`{}` is stepped by the loop head and changed again in the body",
                String::from_utf8_lossy(token.text())
            );
            cx.report_span(shape::span_of(token), crate::symbol(token.parent()), message).emit();
        }
    }
}

/// The update clause of a `for` statement: the expression after its second semicolon.
fn update_clause(statement: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut semicolons = 0;
    for element in statement.elements() {
        match element {
            Element::Token(t) if t.kind() == SEMICOLON => semicolons += 1,
            Element::Node(n) if semicolons == 2 => {
                return (statement.children().last() != Some(n)).then_some(n);
            }
            _ => {}
        }
    }
    None
}

/// The names an update clause writes: the operands of `++` and `--` and the targets of
/// assignments, through commas.
fn counters(update: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    let update = unparen(update);
    let kind = update.kind();
    if kind == SEQUENCE_EXPR {
        return update.children().flat_map(counters).collect();
    }
    let steps = update.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2);
    if ((kind == POSTFIX_EXPR || kind == PREFIX_EXPR) && steps) || kind == ASSIGN_EXPR {
        return update.first_child().map(unparen).filter(|n| n.kind() == NAME_REF).into_iter().collect();
    }
    Vec::new()
}
