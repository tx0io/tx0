use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{
    ASSIGN_EXPR, DO_STMT, EQ, FOR_STMT, IF_STMT, INT_LITERAL, LITERAL, MINUS, PREFIX_EXPR, SEMICOLON,
    WHILE_STMT,
};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule};
use tx0_syntax::{Element, SyntaxNode};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{is_directive, operation};

/// `if (x = 1)`: the condition assigns a constant, so it is always true, or always false
/// for zero, and the variable is overwritten. A comparison, `x == 1`, was meant.
///
/// The assignment must be the whole condition of an `if`, `while`, `do` or `for`, without
/// extra parentheses, which mark an assignment as meant, and the value an integer or
/// character literal. A fix to `==` is offered, but not applied without asking, since it
/// changes what the program does.
pub(crate) struct ConstantAssignmentCondition(RuleInfo);

impl ConstantAssignmentCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-assignment-condition",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a condition assigns a constant where a comparison was meant",
        ))
    }
}

impl Default for ConstantAssignmentCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantAssignmentCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let scopes = Scopes::of(cx);
        for stmt in tree.root().descendants() {
            let Some(condition) = condition_of(stmt) else { continue };
            let Some(op) = operation(condition).filter(|o| o.op() == EQ) else { continue };
            if !constant(op.right) || !as_written(&scopes, condition) {
                continue;
            }
            let (target, value) = (cx.one_line(op.left), cx.one_line(op.right));
            cx.report(
                condition,
                format!("the condition assigns `{value}` to `{target}` instead of comparing them"),
            )
            .note("an assignment of a constant makes the condition always the same")
            .fix(
                Applicability::Unsafe,
                "compare with `==`",
                vec![tx0_diagnostics::Edit {
                    span: tx0_diagnostics::Span::new(
                        op.operator.text_range().start,
                        op.operator.text_range().end,
                    ),
                    replacement: "==".to_owned(),
                }],
            )
            .emit();
        }
    }
}

/// The condition of an `if`, `while`, `do` or `for` statement, if it is an assignment
/// written without extra parentheses.
pub(crate) fn condition_of(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let kind = stmt.kind();
    let parts = || stmt.children().filter(|c| !is_directive(c.kind()));
    let condition = if kind == IF_STMT || kind == WHILE_STMT {
        parts().next()?
    } else if kind == DO_STMT {
        parts().nth(1)?
    } else if kind == FOR_STMT {
        // The expression after the first `;` of the head, if any.
        let mut semicolons = 0;
        let mut found = None;
        for element in stmt.elements() {
            match element {
                Element::Token(t) if t.kind() == SEMICOLON => {
                    semicolons += 1;
                    if semicolons == 2 {
                        break;
                    }
                }
                Element::Node(n)
                    if semicolons == 0
                        && (n.kind() == tx0_cpp::kind::DECLARATION
                            || n.kind() == tx0_cpp::kind::EXPR_STMT) =>
                {
                    semicolons += 1;
                }
                Element::Node(n) if semicolons == 1 => {
                    found = Some(n);
                    break;
                }
                _ => {}
            }
        }
        found?
    } else {
        return None;
    };
    // The condition must sit between the parentheses of the statement: with a macro
    // between `if` and `(`, as in `if FMT_CONSTEXPR20 (c) x = 1;`, the parser takes the
    // body for part of the condition.
    if kind == IF_STMT || kind == WHILE_STMT {
        let open = condition
            .first_token()
            .and_then(tx0_syntax::SyntaxToken::prev_token)
            .is_some_and(|t| t.text() == b"(");
        let close = condition
            .last_token()
            .and_then(tx0_syntax::SyntaxToken::next_token)
            .is_some_and(|t| t.text() == b")");
        if !open || !close {
            return None;
        }
    }
    (condition.kind() == ASSIGN_EXPR).then_some(condition)
}

/// Whether an expression is an integer or character literal, possibly negated.
pub(crate) fn constant(expr: SyntaxNode<'_>) -> bool {
    if expr.kind() == PREFIX_EXPR && expr.first_token().is_some_and(|t| t.kind() == MINUS) {
        return expr.first_child().is_some_and(constant);
    }
    expr.kind() == LITERAL
        && expr
            .first_token()
            .is_some_and(|t| t.kind() == INT_LITERAL || t.kind() == tx0_cpp::kind::CHAR_LITERAL)
}
