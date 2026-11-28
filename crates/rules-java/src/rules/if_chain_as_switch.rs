use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{IF_STMT, LITERAL, NAME_REF};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, operation, unparen};

/// `if (kind == 1) ... else if (kind == 2) ... else if (kind == 3)` repeats the variable and
/// the comparison in every branch, and hides whether two branches test the same value. A
/// `switch` names the variable once and rejects duplicate cases.
///
/// Reported is the first `if` of a chain of at least three conditions, each of which
/// compares the same variable with `==` to a literal or a constant written in upper case,
/// or calls `equals` between that variable and a string literal.
pub(crate) struct IfChainAsSwitch(RuleInfo);

impl IfChainAsSwitch {
    pub(crate) fn new() -> Self {
        Self(info(
            "if-chain-as-switch",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a chain of `if` and `else if` compares one variable with a different constant in each condition, which a `switch` lays out as cases",
        ))
    }
}

impl Default for IfChainAsSwitch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IfChainAsSwitch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(IF_STMT) {
            if stmt.parent().is_some_and(|p| p.kind() == IF_STMT && p.children().nth(2) == Some(stmt)) {
                continue;
            }
            let mut subject: Option<&[u8]> = None;
            let mut count = 0;
            let mut current = Some(stmt);
            while let Some(branch) = current {
                let Some(name) = branch.first_child().and_then(compared) else { break };
                if subject.is_some_and(|s| s != name) {
                    break;
                }
                subject = Some(name);
                count += 1;
                current = branch.children().nth(2).filter(|e| e.kind() == IF_STMT);
            }
            if count >= 3 {
                found.push(stmt);
            }
        }
        for stmt in found {
            let Some(keyword) = stmt.first_token() else { continue };
            super::facts::report_token(
                cx,
                keyword,
                "this chain compares one variable with constants, as a switch would",
            );
        }
    }
}

/// The variable a condition compares with a constant.
fn compared(condition: SyntaxNode<'_>) -> Option<&[u8]> {
    let condition = unparen(condition);
    if let Some(op) = operation(condition).filter(|o| o.operator == "==") {
        let (left, right) = (unparen(op.left), unparen(op.right));
        return match (constant(left), constant(right)) {
            (false, true) if left.kind() == NAME_REF => Some(left.text()),
            (true, false) if right.kind() == NAME_REF => Some(right.text()),
            _ => None,
        };
    }
    let call = Call::of(condition).filter(|c| c.named("equals") && c.arg_count() == 1)?;
    let receiver = unparen(call.receiver?);
    let arg = unparen(call.arguments().next()?);
    let string = |n: SyntaxNode<'_>| super::support::string_value(n).is_some();
    match (string(receiver), string(arg)) {
        (true, false) if arg.kind() == NAME_REF => Some(arg.text()),
        (false, true) if receiver.kind() == NAME_REF => Some(receiver.text()),
        _ => None,
    }
}

/// Whether an expression is a literal other than `null`, or a name in upper case.
fn constant(expr: SyntaxNode<'_>) -> bool {
    if expr.kind() == LITERAL {
        return expr.first_token().is_none_or(|t| t.kind() != tx0_java::kind::NULL_KW);
    }
    let token = match expr.kind() {
        k if k == NAME_REF => expr.first_token(),
        k if k == tx0_java::kind::FIELD_ACCESS => expr.last_token(),
        _ => None,
    };
    token.is_some_and(|t| {
        let text = t.text();
        text.len() > 1 && text.iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_')
    })
}
