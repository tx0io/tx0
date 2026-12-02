use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::{Element, SyntaxNode};
use tx0_ts::kind::{
    ASSIGN_EXPR, BINARY_EXPR, CALL_EXPR, CONDITIONAL_EXPR, FOR_STMT, INDEX_EXPR, MEMBER_EXPR, NAME_REF,
    PAREN_EXPR, PREFIX_EXPR, QUESTION_DOT, R_PAREN,
};

use super::info;
use super::loop_update_mismatch::{head, updated};
use crate::syntax::{operation, recovered, same_tokens, unparen};

/// ```text
/// for (let i = 0; i <= items.length; i++) {
///   total += items[i].price;
/// }
/// ```
///
/// The last index of an array or string is one less than its `length`. A loop that runs
/// while `i <= items.length` reads `items[items.length]` in its last pass, which is
/// `undefined`, so `items[i].price` throws there and a sum turns into `NaN`. `<` was meant.
///
/// Reported are `for` loops that count a variable up by one while it is `<=` the `length`
/// of an array or string named without calls, and whose body reads that array at the
/// counter, as `items[i]`. Bodies that test the counter, mention the `length` again, or
/// read the element only to test it, as `!items[i]`, `items[i] === undefined`,
/// `items[i]?.x` or `items[i] || fallback`, also through a variable it initializes, handle the extra pass on purpose and are left
/// alone, and so are writes such as `items[i] = x`, which append.
pub(crate) struct LoopIndexPastEnd(RuleInfo);

impl LoopIndexPastEnd {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-index-past-end",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a loop runs while its index is `<=` the `length` and reads the element one past the end",
        ))
    }
}

impl Default for LoopIndexPastEnd {
    fn default() -> Self {
        Self::new()
    }
}

/// The body of a `for` statement: the node after its closing parenthesis.
fn body(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut closed = false;
    for element in stmt.elements() {
        match element {
            Element::Token(t) if t.kind() == R_PAREN => closed = true,
            Element::Node(n) if closed => return Some(n),
            _ => {}
        }
    }
    None
}

/// Whether an expression names something without calls: `items`, `this.rows`, `a.b.c`.
fn plain_path(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    match expr.kind() {
        k if k == NAME_REF => true,
        k if k == MEMBER_EXPR => {
            expr.child_token(QUESTION_DOT).is_none() && expr.first_child().is_some_and(plain_path)
        }
        _ => expr.kind() == tx0_ts::kind::THIS_EXPR,
    }
}

/// Whether the value of an element read is only tested, as a loop that goes one past the
/// end on purpose does: negated, compared, defaulted, used as a condition or read further
/// through an optional chain.
fn only_tested(read: SyntaxNode<'_>) -> bool {
    let mut node = read;
    while let Some(parent) = node.parent().filter(|p| p.kind() == PAREN_EXPR) {
        node = parent;
    }
    let Some(parent) = node.parent() else { return false };
    match parent.kind() {
        k if k == PREFIX_EXPR => true,
        k if k == BINARY_EXPR => operation(parent).is_some_and(|o| {
            matches!(o.operator, "===" | "!==" | "==" | "!=" | "&&" | "||" | "??" | "<" | ">" | "<=" | ">=")
        }),
        k if k == CONDITIONAL_EXPR => parent.first_child() == Some(node),
        k if k == MEMBER_EXPR || k == INDEX_EXPR || k == CALL_EXPR => {
            parent.child_token(QUESTION_DOT).is_some()
        }
        k if k == tx0_ts::kind::IF_STMT || k == tx0_ts::kind::WHILE_STMT => true,
        _ => false,
    }
}

/// Whether an element read initializes a variable that the body then only tests, as
/// `const char = path[i]; if (char != null) ...`.
fn held_and_tested(read: SyntaxNode<'_>, body: SyntaxNode<'_>) -> bool {
    let Some(declarator) = read.parent().filter(|p| p.kind() == tx0_ts::kind::DECLARATOR) else {
        return false;
    };
    let Some(name) = declarator.first_child().filter(|n| n.kind() == tx0_ts::kind::NAME) else {
        return false;
    };
    body.descendants().any(|n| n.kind() == NAME_REF && n.text() == name.text() && only_tested(n))
}

impl Rule for LoopIndexPastEnd {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(FOR_STMT) {
            let (Some(condition), Some(update)) = head(stmt) else { continue };
            let Some(name) = updated(update) else { continue };
            let step: Vec<u8> = update.text().iter().copied().filter(|b| !b.is_ascii_whitespace()).collect();
            let up = [name, b"++"].concat() == step
                || [b"++", name].concat() == step
                || [name, b"+=1"].concat() == step;
            if !up {
                continue;
            }
            let Some(op) = operation(condition) else { continue };
            let (counter, bound) = match op.operator {
                "<=" => (unparen(op.left), unparen(op.right)),
                ">=" => (unparen(op.right), unparen(op.left)),
                _ => continue,
            };
            if counter.kind() != NAME_REF || counter.text() != name || bound.kind() != MEMBER_EXPR {
                continue;
            }
            let Some(length) = bound.last_token() else { continue };
            let Some(array) = bound.first_child() else { continue };
            if length.text() != b"length" || bound.child_token(QUESTION_DOT).is_some() || !plain_path(array) {
                continue;
            }
            let Some(body) = body(stmt) else { continue };
            if recovered(stmt) {
                continue;
            }
            let mut handled = false;
            let mut reads = Vec::new();
            for node in body.descendants() {
                match node.kind() {
                    k if k == MEMBER_EXPR && same_tokens(node, bound) => handled = true,
                    k if k == BINARY_EXPR => {
                        if let Some(o) = operation(node)
                            && matches!(o.operator, "===" | "!==" | "==" | "!=" | "<" | "<=" | ">" | ">=")
                            && [o.left, o.right].iter().any(|s| same_tokens(unparen(*s), counter))
                        {
                            handled = true;
                        }
                    }
                    k if k == ASSIGN_EXPR => {
                        // The counter changed in the body: the loop does not simply count.
                        if operation(node).is_some_and(|o| same_tokens(unparen(o.left), counter)) {
                            handled = true;
                        }
                    }
                    k if k == INDEX_EXPR => {
                        let mut parts = node.children();
                        let (Some(object), Some(index)) = (parts.next(), parts.next()) else { continue };
                        if same_tokens(unparen(object), array) && same_tokens(unparen(index), counter) {
                            reads.push(node);
                        }
                    }
                    _ => {}
                }
                if handled {
                    break;
                }
            }
            if handled {
                continue;
            }
            let read = reads.into_iter().find(|r| {
                let written = r
                    .parent()
                    .is_some_and(|p| p.kind() == ASSIGN_EXPR && operation(p).is_some_and(|o| o.left == *r));
                !written
                    && !only_tested(*r)
                    && !held_and_tested(*r, body)
                    && !crate::syntax::in_nested_function(*r, body)
            });
            if let Some(read) = read {
                let fixed = if op.operator == "<=" {
                    format!("{} < {}", cx.text_of(op.left), cx.text_of(op.right))
                } else {
                    format!("{} > {}", cx.text_of(op.left), cx.text_of(op.right))
                };
                found.push((condition, read, fixed));
            }
        }
        for (condition, read, fixed) in found {
            cx.report(condition, "this loop goes on while the index equals the length, and reads the element there, past the end")
                .label(read, "read here")
                .note("the last element is at `length - 1`")
                .fix(Applicability::Unsafe, "stop before the length", vec![replace(condition, fixed)])
                .emit();
        }
    }
}
