use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{
    AMP2, ASSIGN_EXPR, BINARY_EXPR, COMMA, CONDITIONAL_EXPR, DECLARATION, EXPR_STMT, IF_STMT, LT2, MINUS2,
    NAME_REF, PIPE2, PLUS2, POSTFIX_EXPR, PREFIX_EXPR, RETURN_STMT, SIZEOF_EXPR, STMT_EXPR, WHILE_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::facts::name_of;
use crate::scope::{Decl, Scopes};
use crate::syntax::{operation, unparen};

/// `i = i++`, `a[i] = i++` or `f(n++, n)`: the order in which the parts of an expression
/// are evaluated is not fixed, so changing a variable twice, or changing it and reading it
/// elsewhere in the same expression, is undefined behavior; compilers give different
/// results.
///
/// The expression must be a whole expression statement, return value, condition or
/// initializer without `&&`, `||`, `?:` or the comma operator, which order their operands.
/// Only plain variables the file declares count; the value on the right of an assignment
/// may read the variable it assigns, as in `x = x + 1`. An expression that calls a
/// function the file does not declare, which may be a macro, is left alone.
pub(crate) struct UnsequencedModification(RuleInfo);

impl UnsequencedModification {
    pub(crate) fn new() -> Self {
        Self(info(
            "unsequenced-modification",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a variable is changed twice, or changed and read, in one expression without a sequence point between",
        ))
    }
}

impl Default for UnsequencedModification {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnsequencedModification {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for kind in [EXPR_STMT, RETURN_STMT, DECLARATION, IF_STMT, WHILE_STMT] {
            for stmt in cx.nodes_of(kind) {
                // Initializers of declarations outside functions are constant.
                if kind == DECLARATION
                    && stmt.parent().is_none_or(|p| p.kind() != tx0_cpp::kind::COMPOUND_STMT)
                {
                    continue;
                }
                let expressions: Vec<SyntaxNode<'_>> = if kind == DECLARATION {
                    stmt.children()
                        .filter(|c| c.kind() == tx0_cpp::kind::INIT_DECLARATOR)
                        .filter_map(|d| {
                            d.children().last().filter(|_| d.child_token(tx0_cpp::kind::EQ).is_some())
                        })
                        .collect()
                } else {
                    stmt.first_child().into_iter().collect()
                };
                for expr in expressions {
                    // One change that is the whole expression, as `x = y + 1` or `i++`,
                    // cannot conflict with anything.
                    let mut changing = expr.descendants().filter(|n| {
                        n.kind() == ASSIGN_EXPR
                            || ((n.kind() == POSTFIX_EXPR || n.kind() == PREFIX_EXPR)
                                && n.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2))
                    });
                    let first = changing.next();
                    if first.is_none() || (first == Some(expr) && changing.next().is_none()) {
                        continue;
                    }
                    let unknown_call = expr.descendants().any(|n| {
                        n.kind() == tx0_cpp::kind::MACRO_ARG
                            || crate::syntax::Call::of(n)
                                .is_some_and(|c| !super::known_function(&scopes, c.name()))
                            || (n.kind() == tx0_cpp::kind::CALL_EXPR && crate::syntax::Call::of(n).is_none())
                    });
                    if crate::syntax::is_statement(expr.kind()) || ordered(expr) || unknown_call {
                        continue;
                    }
                    let Some((decl, place)) = conflict(&scopes, expr) else { continue };
                    if !as_written(&scopes, expr) {
                        continue;
                    }
                    let name = name_of(decl.name);
                    cx.report(place, format!("`{name}` is changed and used again in the same expression"))
                        .note("the order of evaluation is not fixed; split the expression into statements")
                        .emit();
                }
            }
        }
    }
}

/// Whether an expression holds an operator that orders its operands, or a statement.
fn ordered(expr: SyntaxNode<'_>) -> bool {
    expr.descendants().any(|n| {
        n.kind() == CONDITIONAL_EXPR
            || n.kind() == STMT_EXPR
            || n.kind() == tx0_cpp::kind::LAMBDA_EXPR
            || (n.kind() == BINARY_EXPR
                && operation(n)
                    .is_some_and(|o| [AMP2, PIPE2, COMMA, LT2, crate::syntax::GT2].contains(&o.op())))
    })
}

/// A variable that the expression changes and uses elsewhere without an order, and the
/// second place.
fn conflict<'a, 's>(scopes: &Scopes<'s>, expr: SyntaxNode<'a>) -> Option<(Decl<'s>, SyntaxNode<'a>)> {
    // Each change: the variable and the node that changes it.
    let mut changes: Vec<(Decl<'s>, SyntaxNode<'a>)> = Vec::new();
    for n in expr.descendants() {
        if n.ancestors().take_while(|a| *a != expr).any(|a| a.kind() == SIZEOF_EXPR) {
            continue;
        }
        let target = match n.kind() {
            k if k == ASSIGN_EXPR => n.first_child(),
            k if k == POSTFIX_EXPR || k == PREFIX_EXPR => n
                .child_tokens()
                .any(|t| t.kind() == PLUS2 || t.kind() == MINUS2)
                .then(|| n.first_child())
                .flatten(),
            _ => None,
        };
        let Some(decl) = target.and_then(|t| scopes.decl_of(t)) else { continue };
        if !decl.is_object() || !decl.certain() {
            continue;
        }
        changes.push((decl, n));
    }
    for (i, (decl, node)) in changes.iter().enumerate() {
        if let Some((_, other)) =
            changes[i + 1..].iter().find(|(d, n)| d == decl && !called_within(*node, *n))
        {
            return Some((*decl, *other));
        }
        let target = node.first_child()?;
        let read = expr.descendants().find(|n| {
            n.kind() == NAME_REF
                && scopes.decl_of(*n) == Some(*decl)
                && *n != unparen(target)
                && !(node.kind() == ASSIGN_EXPR && n.ancestors().any(|a| a == *node))
                && !n.ancestors().take_while(|a| *a != expr).any(|a| a.kind() == SIZEOF_EXPR)
                && !n.parent().is_some_and(|p| {
                    p.kind() == ASSIGN_EXPR && p.first_child() == Some(*n) && called_within(p, *node)
                })
        });
        if let Some(read) = read {
            return Some((*decl, read));
        }
    }
    None
}

/// Whether one change is an assignment and the other sits in the arguments of a call in
/// its value, as in `s = strchr(++s, c)`: the call orders the arguments before the
/// assignment.
fn called_within(a: SyntaxNode<'_>, b: SyntaxNode<'_>) -> bool {
    let inside = |outer: SyntaxNode<'_>, inner: SyntaxNode<'_>| {
        outer.kind() == ASSIGN_EXPR
            && inner.ancestors().take_while(|x| *x != outer).any(|x| x.kind() == tx0_cpp::kind::CALL_EXPR)
    };
    inside(a, b) || inside(b, a)
}
