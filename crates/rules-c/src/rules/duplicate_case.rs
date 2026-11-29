use std::collections::HashMap;

use tx0_c::kind::{
    AMP, BINARY_EXPR, CARET, CASE_LABEL, DOT3, ENUMERATOR, ENUMERATOR_LIST, EQ, GT2, LITERAL, LT2, MINUS,
    NAME_REF, PIPE, PLUS, PREFIX_EXPR, STAR, SWITCH_STMT, TILDE, TOKEN_TREE,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{NodeId, SyntaxNode};

use super::{as_written, info};
use crate::scope::{DeclKind, Scopes, Target};
use crate::syntax::{char_literal, int_literal, is_directive, literal_token, operation, unparen};

/// `case 2: ... case 1 + 1:`: two labels of one `switch` with the same value. A compiler
/// rejects that, so in code that compiles it is a mistake made by a macro or found only in
/// some configurations; in an editor it is found before compiling.
///
/// Values are worked out from integer and character literals, enumerators declared in the
/// file and the arithmetic between them. An enumerator after a directive in its list, or
/// one declared differently in other branches of a conditional directive, has no value
/// here, and labels with a conditional directive between them are not compared, since they
/// may never be compiled together.
pub(crate) struct DuplicateCase(RuleInfo);

impl DuplicateCase {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-case",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "two case labels have the same value",
        ))
    }
}

impl Default for DuplicateCase {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateCase {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SWITCH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut values = Values { scopes: &scopes, enumerators: HashMap::new() };
        for switch in cx.nodes_of(SWITCH_STMT) {
            let labels = switch
                .descendants()
                .filter(|n| n.kind() == CASE_LABEL)
                .filter(|n| n.ancestors().find(|a| a.kind() == SWITCH_STMT) == Some(switch));
            // The labels of each value so far, in order.
            let mut seen: HashMap<i128, Vec<SyntaxNode<'_>>> = HashMap::new();
            for label in labels {
                if label.child_token(DOT3).is_some() || !as_written(&scopes, label) {
                    continue;
                }
                let Some(expr) = label.first_child() else { continue };
                let Some(value) = values.of(expr) else { continue };
                let same = seen.entry(value).or_default();
                let earlier = same.iter().find(|e| {
                    !scopes.regions().conditional_between(e.text_range().start, expr.text_range().end)
                });
                if let Some(&earlier) = earlier {
                    let text = cx.one_line(expr);
                    cx.report(expr, format!("the case `{text}` has the value {value} of an earlier case"))
                        .label(earlier, "first used here")
                        .note("only the first label with a value is ever chosen")
                        .emit();
                }
                same.push(expr);
            }
        }
    }
}

/// Integer constant expressions, with the values of enumerators computed once.
struct Values<'s, 'a> {
    scopes: &'s Scopes<'a>,
    enumerators: HashMap<NodeId, Option<i128>>,
}

impl<'a> Values<'_, 'a> {
    fn of(&mut self, expr: SyntaxNode<'a>) -> Option<i128> {
        let expr = unparen(expr);
        let kind = expr.kind();
        if kind == LITERAL {
            let token = literal_token(expr)?;
            if token.kind() == tx0_c::kind::CHAR_LITERAL {
                return char_literal(token.text()).map(i128::from);
            }
            return int_literal(token.text()).map(|(v, _, _)| i128::from(v));
        }
        if kind == NAME_REF {
            let Target::Decl(decl) = self.scopes.resolve(expr) else { return None };
            if decl.kind != DeclKind::Enumerator || !decl.certain() {
                return None;
            }
            return self.enumerator(decl.node);
        }
        if kind == PREFIX_EXPR {
            let operand = self.of(expr.first_child()?)?;
            return match expr.first_token()?.kind() {
                k if k == MINUS => operand.checked_neg(),
                k if k == PLUS => Some(operand),
                k if k == TILDE => Some(!operand),
                _ => None,
            };
        }
        if kind == BINARY_EXPR {
            let op = operation(expr)?;
            let (a, b) = (self.of(op.left)?, self.of(op.right)?);
            let small = |v: i128| (-(1 << 64)..(1 << 64)).contains(&v).then_some(v);
            return small(match op.op() {
                k if k == PLUS => a.checked_add(b)?,
                k if k == MINUS => a.checked_sub(b)?,
                k if k == STAR => a.checked_mul(b)?,
                k if k == LT2 => a.checked_shl(u32::try_from(b).ok().filter(|s| *s < 64)?)?,
                k if k == GT2 => a.checked_shr(u32::try_from(b).ok().filter(|s| *s < 64)?)?,
                k if k == PIPE => a | b,
                k if k == AMP => a & b,
                k if k == CARET => a ^ b,
                _ => return None,
            });
        }
        None
    }

    /// The value of an enumerator, from the start of its list.
    fn enumerator(&mut self, node: SyntaxNode<'a>) -> Option<i128> {
        if let Some(value) = self.enumerators.get(&node.id()) {
            return *value;
        }
        let list = node.parent().filter(|p| p.kind() == ENUMERATOR_LIST)?;
        let mut next = Some(0_i128);
        let mut found = None;
        for child in list.children() {
            if is_directive(child.kind()) {
                // The enumerators after a directive may be counted from another start.
                next = None;
                continue;
            }
            if child.kind() != ENUMERATOR {
                continue;
            }
            let value = if child.child(TOKEN_TREE).is_some() {
                None
            } else if child.child_token(EQ).is_some() {
                child.children().last().filter(|e| e.kind() != tx0_c::kind::NAME).and_then(|e| self.of(e))
            } else {
                next
            };
            self.enumerators.insert(child.id(), value);
            if child == node {
                found = value;
                break;
            }
            next = value.and_then(|v| v.checked_add(1));
        }
        found
    }
}
