use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Applicability;
use tx0_java::kind::{
    ARG_LIST, ARRAY_ACCESS, ASSIGN_EXPR, DECLARATOR, DO_STMT, FIELD_ACCESS, IF_STMT, LITERAL, METHOD_CALL,
    NAME_REF, NEW_EXPR, PAREN_EXPR, RETURN_STMT, SWITCH_EXPR, SWITCH_STMT, SYNCHRONIZED_STMT, THIS_EXPR,
    THROW_STMT, WHILE_STMT,
};
use tx0_rule::replace;
use tx0_syntax::SyntaxNode;

/// Parentheses that change nothing make the reader look for the precedence question they
/// answer.
///
/// Reported are parentheses directly around other parentheses, around the whole condition
/// of an `if`, loop, `switch` or `synchronized`, and around a single name, literal, call,
/// field access or instance creation where it stands as a whole value: returned, thrown,
/// assigned, used to initialize a variable or passed as an argument. The fix removes them.
pub(crate) struct RedundantParentheses(RuleInfo);

impl RedundantParentheses {
    pub(crate) fn new() -> Self {
        Self(info(
            "extra-parentheses",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "parentheses enclose an expression that needs none, such as a name, a call or another parenthesized expression",
        ))
    }
}

impl Default for RedundantParentheses {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantParentheses {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for paren in cx.nodes_of(PAREN_EXPR) {
            let Some(inner) = paren.first_child() else { continue };
            let Some(parent) = paren.parent() else { continue };
            let pk = parent.kind();
            if inner.kind() == ASSIGN_EXPR {
                continue;
            }
            let redundant = pk == PAREN_EXPR
                || (condition_of(parent) == Some(paren))
                || (primary(inner) && whole_value(parent, paren));
            if redundant {
                found.push((paren, inner));
            }
        }
        for (paren, inner) in found {
            let text = cx.text_of(inner).to_owned();
            cx.report(paren, "these parentheses change nothing")
                .fix(Applicability::Safe, "remove the parentheses", vec![replace(paren, text)])
                .emit();
        }
    }
}

/// The condition of a statement whose syntax already puts it in parentheses.
fn condition_of(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let kind = stmt.kind();
    if [IF_STMT, WHILE_STMT, SWITCH_STMT, SWITCH_EXPR, SYNCHRONIZED_STMT].contains(&kind) {
        return stmt.first_child();
    }
    if kind == DO_STMT {
        return stmt.children().nth(1);
    }
    None
}

/// Whether an expression binds tighter than any operator around it.
fn primary(expr: SyntaxNode<'_>) -> bool {
    [NAME_REF, LITERAL, METHOD_CALL, FIELD_ACCESS, THIS_EXPR, NEW_EXPR, ARRAY_ACCESS].contains(&expr.kind())
}

/// Whether `expr` is the whole value of `parent`: what it returns, throws, assigns or
/// passes.
fn whole_value(parent: SyntaxNode<'_>, expr: SyntaxNode<'_>) -> bool {
    let kind = parent.kind();
    if kind == RETURN_STMT || kind == THROW_STMT || kind == ARG_LIST || kind == DECLARATOR {
        return true;
    }
    kind == ASSIGN_EXPR && parent.children().nth(1) == Some(expr)
}
