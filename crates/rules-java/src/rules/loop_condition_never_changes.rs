use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    BANG, BINARY_EXPR, CONTINUE_STMT, DO_STMT, FOR_STMT, LITERAL, MINUS, NAME_REF, NAME_TOKENS, PAREN_EXPR,
    PREFIX_EXPR, PRIMITIVE_TYPE, RETURN_STMT, SEMICOLON, THROW_STMT, TILDE, WHILE_STMT, YIELD_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::{Element, SyntaxNode};

use super::facts::{changes, local_var};
use super::info;
use crate::scope::{Scopes, Variable};
use crate::syntax::{breaks_out, is_body, one_line, recovered};

/// `while (i < n) { total += i; }` never ends once it starts: its condition reads only
/// local variables, and nothing in the loop changes them. The step was forgotten, or the
/// update of a `for` loop changes another variable than the one the condition tests, as in
/// `for (int i = 0; i < n; j++)`.
///
/// The condition must consist of local variables and parameters of primitive types,
/// literals and operators, without calls, fields or array elements, which code elsewhere
/// could change. The loop must not assign, increment or decrement any of the variables,
/// and must not be left by `break`, `return`, `throw`, `yield`, a `continue` with a label,
/// or a call of `exit`. Only an exception thrown from a call could still end it.
pub(crate) struct LoopConditionNeverChanges(RuleInfo);

impl LoopConditionNeverChanges {
    pub(crate) fn new() -> Self {
        Self(info(
            "frozen-loop-condition",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a loop tests only local variables that the loop never changes, so once entered it never ends",
        ))
    }
}

impl Default for LoopConditionNeverChanges {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopConditionNeverChanges {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for kind in [WHILE_STMT, DO_STMT, FOR_STMT] {
            for stmt in cx.nodes_of(kind) {
                let Some(condition) = condition(stmt) else { continue };
                let Some(vars) = tested_locals(&scopes, condition) else { continue };
                if vars.is_empty() || recovered(stmt) {
                    continue;
                }
                if vars.iter().any(|v| changes(&scopes, stmt, *v)) || leaves(stmt) {
                    continue;
                }
                found.push((stmt, condition, vars));
            }
        }
        found.sort_by_key(|(n, ..)| n.id());
        for (_, condition, vars) in found {
            let names: Vec<String> =
                vars.iter().map(|v| format!("`{}`", String::from_utf8_lossy(v.name.text()))).collect();
            let message = format!(
                "the condition `{}` reads only {}, which this loop never changes",
                one_line(cx, condition),
                names.join(", ")
            );
            cx.report(condition, message).emit();
        }
    }
}

/// The condition of a `while`, `do` or `for` loop.
pub(super) fn condition(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let kind = stmt.kind();
    if kind == WHILE_STMT {
        return stmt.first_child();
    }
    if kind == DO_STMT {
        return stmt.children().nth(1);
    }
    let mut semicolons = 0;
    for element in stmt.elements() {
        match element {
            Element::Token(t) if t.kind() == SEMICOLON => semicolons += 1,
            Element::Node(n) if semicolons == 1 => return Some(n),
            _ if semicolons > 1 => return None,
            _ => {}
        }
    }
    None
}

/// The local variables a condition reads, if it is made of nothing but locals and
/// parameters of primitive types, literals and operators.
fn tested_locals<'a>(scopes: &Scopes<'a>, condition: SyntaxNode<'_>) -> Option<Vec<Variable<'a>>> {
    let mut vars: Vec<Variable<'a>> = Vec::new();
    for node in std::iter::once(condition).chain(condition.descendants()) {
        let kind = node.kind();
        if kind == NAME_REF {
            let var = local_var(scopes, node)?;
            if var.array || var.ty.is_none_or(|t| t.kind() != PRIMITIVE_TYPE) {
                return None;
            }
            if !vars.contains(&var) {
                vars.push(var);
            }
        } else if kind == PREFIX_EXPR {
            if !node.child_tokens().any(|t| t.kind() == BANG || t.kind() == MINUS || t.kind() == TILDE) {
                return None;
            }
        } else if kind != LITERAL && kind != BINARY_EXPR && kind != PAREN_EXPR {
            return None;
        }
    }
    Some(vars)
}

/// Whether a loop may be left other than by its condition or an exception.
fn leaves(stmt: SyntaxNode<'_>) -> bool {
    if breaks_out(stmt) {
        return true;
    }
    let mut stack: Vec<SyntaxNode<'_>> = stmt.children().collect();
    while let Some(node) = stack.pop() {
        if is_body(node) {
            continue;
        }
        let kind = node.kind();
        if kind == RETURN_STMT || kind == THROW_STMT || kind == YIELD_STMT {
            return true;
        }
        if kind == CONTINUE_STMT && node.child_tokens().any(|t| NAME_TOKENS.contains(t.kind())) {
            return true;
        }
        if kind == tx0_java::kind::METHOD_CALL
            && crate::syntax::Call::of(node).is_some_and(|c| c.named("exit") || c.named("halt"))
        {
            return true;
        }
        stack.extend(node.children());
    }
    false
}
