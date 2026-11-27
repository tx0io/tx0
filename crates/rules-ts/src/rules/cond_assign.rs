use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::{Element, SyntaxNode};
use tx0_ts::kind::{
    ASSIGN_EXPR, DO_STMT, FOR_STMT, IF_STMT, INDEX_EXPR, MEMBER_EXPR, NAME_REF, SEMICOLON, WHILE_STMT,
};

use super::info;
use crate::syntax::{constant, may_vary, one_line, operation, recovered, unparen};

/// `if (user = current)`: an assignment where a condition is expected is often a
/// comparison that lost an `=`.
///
/// The conditions of `if`, `while`, `do-while` and `for` are checked. Only assignments of
/// a value that reads like the other side of a comparison are reported: a literal, a
/// variable or a property. Assigning the result of a call and testing it, as in
/// `while (node = queue.shift())`, is a common idiom and left alone, and so is an
/// assignment wrapped in a second pair of parentheses, the usual way to say it is meant.
/// Compound assignments such as `+=` are not mistaken comparisons either.
pub(crate) struct CondAssign(RuleInfo);

impl CondAssign {
    pub(crate) fn new() -> Self {
        Self(info(
            "cond-assign",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a condition is an assignment, which may be a mistyped comparison",
        ))
    }
}

impl Default for CondAssign {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CondAssign {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        for node in tree.root().descendants() {
            let Some(condition) = condition(node) else { continue };
            let Some(op) = operation(condition).filter(|op| op.operator == "=") else { continue };
            if condition.kind() != ASSIGN_EXPR || !comparable(op.right) || recovered(condition) {
                continue;
            }
            let text = one_line(cx, condition);
            cx.report(condition, format!("`{text}` assigns; did you mean to compare?"))
                .note("if the assignment is meant, wrap it in another pair of parentheses")
                .emit();
        }
    }
}

/// The condition of a statement, as written between its parentheses.
fn condition(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let kind = node.kind();
    if kind == IF_STMT || kind == WHILE_STMT {
        return node.first_child();
    }
    if kind == DO_STMT {
        return node.children().nth(1);
    }
    if kind == FOR_STMT {
        let mut semicolons = 0;
        for element in node.elements() {
            match element {
                Element::Token(t) if t.kind() == SEMICOLON => semicolons += 1,
                Element::Node(n) if semicolons == 1 => return Some(n),
                _ => {}
            }
        }
    }
    None
}

/// Whether a value reads like the operand of a comparison: a literal, a variable or a
/// property, rather than something computed for the assignment.
fn comparable(value: SyntaxNode<'_>) -> bool {
    let value = unparen(value);
    let kind = value.kind();
    constant(value).is_some()
        || kind == NAME_REF
        || ((kind == MEMBER_EXPR || kind == INDEX_EXPR) && !may_vary(value))
}
