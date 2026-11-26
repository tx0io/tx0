//! The rules of the Go pack.

use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    AMP_AMP, AMP_CARET, ASSIGN_STMT, BINARY_EXPR, BLOCK, BREAK_STMT, CALL_EXPR, CARET, CASE_CLAUSE, COLON,
    COMM_CLAUSE, CONTINUE_STMT, EQ, EXPR_LIST, EXPR_STMT, FALLTHROUGH_STMT, GOTO_STMT, GT, GT_EQ,
    LABELED_STMT, LT, LT_EQ, NAME, PERCENT, PIPE_PIPE, RETURN_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{may_vary, operator, same_tokens, unparen};

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(SelfAssignment::new()),
        Box::new(IdenticalOperands::new()),
        Box::new(UnreachableCode::new()),
    ]
}

fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo {
        id: format!("tx0/go:{name}"),
        tier,
        level,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        params: Vec::new(),
        summary: summary.to_owned(),
        version: 1,
    }
}

/// `x = x`: an assignment of a variable to itself does nothing, and usually stands for an
/// assignment to something else, such as a field of the same name.
pub(crate) struct SelfAssignment(RuleInfo);

impl SelfAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-assignment",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a value is assigned to itself",
        ))
    }
}

impl Default for SelfAssignment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelfAssignment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        for stmt in tree.root().descendants().filter(|n| n.kind() == ASSIGN_STMT) {
            if stmt.child_token(EQ).is_none() {
                continue;
            }
            let lists: Vec<SyntaxNode<'_>> = stmt.children().filter(|n| n.kind() == EXPR_LIST).collect();
            let [left, right] = lists.as_slice() else { continue };
            let (left, right): (Vec<_>, Vec<_>) = (left.children().collect(), right.children().collect());
            if left.len() != right.len() {
                continue;
            }
            for (l, r) in left.iter().zip(&right) {
                let blank = l.kind() == NAME && l.text() == b"_";
                if !blank && same_tokens(*l, *r) && !may_vary(*l) {
                    let target = cx.text_of(*l).to_owned();
                    cx.report(*l, format!("`{target}` is assigned to itself"))
                        .note("an assignment of a value to itself has no effect")
                        .emit();
                }
            }
        }
    }
}

/// `a && a`, `n % n`: an operator applied to the same operand twice gives a fixed or
/// redundant result, which usually means one side was meant to be something else.
///
/// Left out are the operators where a repeated operand is an idiom for floating-point
/// values, which cannot be told apart without types: `x != x` detects a NaN and `f - f` an
/// infinity, so `==`, `!=`, `-` and `/` are not checked. So are `|`, `&` and `+`, and
/// operands made only of literals, such as `8 / 8` in a table of constants.
pub(crate) struct IdenticalOperands(RuleInfo);

impl IdenticalOperands {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-operands",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "both operands of an operator are the same",
        ))
    }
}

impl Default for IdenticalOperands {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IdenticalOperands {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flagged = [AMP_AMP, PIPE_PIPE, LT, LT_EQ, GT, GT_EQ, PERCENT, CARET, AMP_CARET];
        let tree = cx.tree();
        for expr in tree.root().descendants().filter(|n| n.kind() == BINARY_EXPR) {
            let Some(op) = operator(expr) else { continue };
            if !flagged.contains(&op) {
                continue;
            }
            let operands: Vec<SyntaxNode<'_>> = expr.children().collect();
            let [left, right] = operands.as_slice() else { continue };
            let (left, right) = (unparen(*left), unparen(*right));
            let names = std::iter::once(left).chain(left.descendants()).any(|n| n.kind() == NAME);
            if names && same_tokens(left, right) && !may_vary(left) {
                let operand = cx.text_of(left).to_owned();
                let op =
                    String::from_utf8_lossy(expr.child_tokens().next().map_or(b"" as &[u8], |t| t.text()))
                        .into_owned();
                cx.report(expr, format!("both operands of `{op}` are `{operand}`")).emit();
            }
        }
    }
}

/// Statements after `return`, `goto`, `break`, `continue`, `fallthrough` or `panic(...)`
/// in the same block never run. A labelled statement is reachable through its label and
/// ends the unreachable part.
pub(crate) struct UnreachableCode(RuleInfo);

impl UnreachableCode {
    pub(crate) fn new() -> Self {
        Self(info("unreachable-code", Tier::Default, Level::Warning, &["bug"], "code that can never run"))
    }
}

impl Default for UnreachableCode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnreachableCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        for list in
            tree.root().descendants().filter(|n| [BLOCK, CASE_CLAUSE, COMM_CLAUSE].contains(&n.kind()))
        {
            let statements = statements(list);
            for pair in statements.windows(2) {
                let (last, next) = (pair[0], pair[1]);
                if terminates(last) && next.kind() != LABELED_STMT {
                    cx.report(next, "this code is never reached").label(last, "control leaves here").emit();
                    break;
                }
            }
        }
    }
}

/// The statements of a block, or of a case clause after its colon.
fn statements(list: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    let start = if list.kind() == BLOCK {
        0
    } else {
        match list.child_token(COLON) {
            Some(colon) => colon.text_range().end,
            None => return Vec::new(),
        }
    };
    list.children().filter(|n| n.text_range().start >= start).collect()
}

fn terminates(stmt: SyntaxNode<'_>) -> bool {
    let kind = stmt.kind();
    if [RETURN_STMT, GOTO_STMT, BREAK_STMT, CONTINUE_STMT, FALLTHROUGH_STMT].contains(&kind) {
        return true;
    }
    // A call of the built-in `panic`.
    kind == EXPR_STMT
        && stmt.first_child().is_some_and(|call| {
            call.kind() == CALL_EXPR
                && call.first_child().is_some_and(|f| f.kind() == NAME && f.text() == b"panic")
        })
}
