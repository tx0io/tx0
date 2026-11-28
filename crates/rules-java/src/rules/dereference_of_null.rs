use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    ARRAY_ACCESS, BINARY_EXPR, CONDITIONAL_EXPR, FIELD_ACCESS, IF_STMT, LITERAL, METHOD_CALL, NAME_REF,
    NULL_KW,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::facts::{changes, local_var};
use super::info;
use super::null_flow::null_uses;
use crate::scope::{Scopes, Variable};
use crate::syntax::{is_body, operation, recovered, unparen};

/// `if (name == null) { log.warn("missing " + name.trim()); }` throws a
/// `NullPointerException` on the very path where `name` was found to be `null`. So do
/// `user == null && user.isAdmin()` and `user != null || user.isGuest()`, where the
/// right operand runs only when the left one found `null`. The test was likely meant the
/// other way round, or the wrong variable is used.
///
/// Reported is a field access, method call or array access on a local variable or
/// parameter where a test has just shown it to be `null`: in the branch of an `if` or a
/// conditional expression that runs when `x == null` holds, alone or in a chain of `&&`,
/// or when `x != null` fails, alone or in a chain of `||`, and in the right operand of
/// `&&` and `||` alike. A branch that assigns the variable anywhere is left alone, and so
/// is code inside lambdas and class bodies.
///
/// Beyond the tests right before it, the rule follows each method through the shared IR
/// with the nullness analysis, which keeps a few paths apart, and also reports a
/// dereference of a local variable that is `null` on every path that reaches it, as after
/// `Connection c = null;` with every assignment on a path that never gets there. Such a
/// variable must be compared with `null` or assigned `null` somewhere in the source, and a
/// dereference in a `try` block that catches `NullPointerException` or a supertype is left
/// alone, since it may be meant to throw.
pub(crate) struct DereferenceOfNull(RuleInfo);

impl DereferenceOfNull {
    pub(crate) fn new() -> Self {
        Self(info(
            "dereference-of-null",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a variable is dereferenced right where a test has shown it to be null",
        ))
    }
}

impl Default for DereferenceOfNull {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DereferenceOfNull {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        let mut look = |condition, when, region| look_into(&scopes, condition, when, region, &mut found);
        for stmt in cx.nodes_of(IF_STMT) {
            let mut children = stmt.children();
            let (Some(condition), Some(then)) = (children.next(), children.next()) else { continue };
            look(condition, true, then);
            if let Some(otherwise) = children.next() {
                look(condition, false, otherwise);
            }
        }
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let mut children = expr.children();
            let (Some(condition), Some(then), Some(otherwise)) =
                (children.next(), children.next(), children.next())
            else {
                continue;
            };
            look(condition, true, then);
            look(condition, false, otherwise);
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let when = match op.operator {
                "&&" => true,
                "||" => false,
                _ => continue,
            };
            // A chain `a && b && c` nests to the left. It is walked once from its top, and
            // each operand is looked into with what the operands before it test, so that a
            // long chain takes linear time.
            let inner = expr.parent().filter(|p| p.kind() == BINARY_EXPR).and_then(operation);
            if inner.is_some_and(|parent| parent.operator == op.operator && parent.left == expr) {
                continue;
            }
            let mut operands = vec![op.right];
            let mut left = op.left;
            while let Some(next) =
                operation(left).filter(|o| left.kind() == BINARY_EXPR && o.operator == op.operator)
            {
                operands.push(next.right);
                left = next.left;
            }
            operands.push(left);
            operands.reverse();
            let mut tested = Vec::new();
            for pair in operands.windows(2) {
                tested.extend(null_vars(&scopes, pair[0], when));
                for &var in &tested {
                    if !changes(&scopes, pair[1], var) {
                        found.extend(dereferences(&scopes, pair[1], var).into_iter().map(|d| (d, var)));
                    }
                }
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        found.dedup_by_key(|(n, _)| n.id());
        let mut traced = Vec::new();
        for use_ in null_uses(cx).into_iter().filter(|u| u.always) {
            let known = use_.node.parent().is_some_and(|p| found.iter().any(|(n, _)| *n == p));
            if !known && !recovered(use_.node) {
                traced.push((use_.node, use_.var));
            }
        }
        for (deref, var) in found {
            if recovered(deref) {
                continue;
            }
            let name = String::from_utf8_lossy(var.name.text()).into_owned();
            cx.report(deref, format!("`{name}` is null here, as the test before shows, so this throws"))
                .emit();
        }
        for (node, var) in traced {
            let name = String::from_utf8_lossy(var.name.text()).into_owned();
            cx.report(node, format!("`{name}` is null on every path to here, so dereferencing it throws"))
                .note("every path that reaches this point assigns `null` to it or has found it to be `null`")
                .emit();
        }
    }
}

/// Collects the dereferences in `region` of the variables that `condition` shows to be
/// `null` when it evaluates to `when`.
fn look_into<'a, 'b>(
    scopes: &Scopes<'b>,
    condition: SyntaxNode<'_>,
    when: bool,
    region: SyntaxNode<'a>,
    found: &mut Vec<(SyntaxNode<'a>, Variable<'b>)>,
) {
    for var in null_vars(scopes, condition, when) {
        if changes(scopes, region, var) {
            continue;
        }
        for deref in dereferences(scopes, region, var) {
            found.push((deref, var));
        }
    }
}

/// The local variables that a condition shows to be `null` when it evaluates to `when`.
fn null_vars<'a>(scopes: &Scopes<'a>, condition: SyntaxNode<'_>, when: bool) -> Vec<Variable<'a>> {
    let mut out = Vec::new();
    let mut stack = vec![condition];
    while let Some(node) = stack.pop() {
        let node = unparen(node);
        let Some(op) = operation(node).filter(|_| node.kind() == BINARY_EXPR) else { continue };
        match (op.operator, when) {
            ("&&", true) | ("||", false) => stack.extend([op.left, op.right]),
            ("==", true) | ("!=", false) => {
                let var = if is_null(op.right) {
                    local_var(scopes, op.left)
                } else if is_null(op.left) {
                    local_var(scopes, op.right)
                } else {
                    None
                };
                out.extend(var);
            }
            _ => {}
        }
    }
    out
}

fn is_null(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL && expr.first_token().is_some_and(|t| t.kind() == NULL_KW)
}

/// The places in a region where a variable is dereferenced, outside lambdas and class
/// bodies.
fn dereferences<'a>(scopes: &Scopes<'_>, region: SyntaxNode<'a>, var: Variable<'_>) -> Vec<SyntaxNode<'a>> {
    let mut out = Vec::new();
    let mut stack = vec![region];
    while let Some(node) = stack.pop() {
        if is_body(node) {
            continue;
        }
        if node.kind() == NAME_REF
            && local_var(scopes, node) == Some(var)
            && let Some(parent) = node.parent()
        {
            let receiver = match parent.kind() {
                k if k == FIELD_ACCESS || k == ARRAY_ACCESS => parent.first_child() == Some(node),
                k if k == METHOD_CALL => {
                    crate::syntax::Call::of(parent).is_some_and(|c| c.receiver == Some(node))
                }
                _ => false,
            };
            if receiver {
                out.push(parent);
            }
        }
        stack.extend(node.children());
    }
    out
}
