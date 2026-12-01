use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    AND_KW, ANN_ASSIGN_STMT, ASSERT_STMT, ASSIGN_STMT, ATTRIBUTE_EXPR, AUG_ASSIGN_STMT, BINARY_EXPR, BLOCK,
    CLASS_DEF, COMP_IF, CONDITIONAL_EXPR, DECORATOR, ELIF_CLAUSE, FUNCTION_DEF, IDENT, IF_STMT, NAME, NOT_KW,
    OR_KW, UNARY_EXPR, WHILE_STMT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::defs::{Params, class_of, decorator_names};
use crate::syntax::unparen;

/// `if self.is_ready:` where `is_ready` is a method tests the bound method, which is always
/// true, instead of calling it: the branch runs every time, and `if not self.is_ready:`
/// never does. `self.is_ready()` was meant.
///
/// Reported is `self.name` tested as a condition, alone, negated with `not`, or joined
/// with `and` and `or`, in a method of a class whose body defines `name` with `def` and
/// nothing else: no decorator other than `abstractmethod`, `staticmethod`,
/// `classmethod` and `override`, no other statement of the class that binds the name, and
/// no assignment to `self.name` anywhere in the class.
pub(crate) struct MethodTestedAsValue(RuleInfo);

impl MethodTestedAsValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "method-tested-as-value",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a method is tested as a condition without being called, so the test is always true",
        ))
    }
}

impl Default for MethodTestedAsValue {
    fn default() -> Self {
        Self::new()
    }
}

const PLAIN_DECORATORS: [&[u8]; 4] = [b"abstractmethod", b"staticmethod", b"classmethod", b"override"];

impl Rule for MethodTestedAsValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DEF]).text(&["self."])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut conditions = Vec::new();
        for kind in [IF_STMT, ELIF_CLAUSE, WHILE_STMT, ASSERT_STMT, COMP_IF] {
            conditions.extend(cx.nodes_of(kind).filter_map(tx0_syntax::SyntaxNode::first_child));
        }
        conditions.extend(cx.nodes_of(CONDITIONAL_EXPR).filter_map(|n| n.children().nth(1)));
        conditions.sort_by_key(|n| n.id());
        let mut tested = Vec::new();
        for condition in conditions {
            operands(condition, &mut tested);
        }
        for attr in tested {
            let Some(receiver) = attr.first_child().filter(|r| r.kind() == NAME) else { continue };
            let Some(name) = attr.child_token(IDENT).map(tx0_syntax::SyntaxToken::text) else { continue };
            let Some(def) = attr.ancestors().find(|a| a.kind() == FUNCTION_DEF) else { continue };
            let Some(class) = class_of(def) else { continue };
            let first = Params::of(def)
                .and_then(|p| p.positional.first().copied())
                .and_then(|p| p.child_token(IDENT))
                .map(tx0_syntax::SyntaxToken::text);
            if first != Some(receiver.text()) || decorator_names(def).any(|d| d == b"staticmethod") {
                continue;
            }
            if !plain_method(class, name) || assigned_on_instance(class, name) {
                continue;
            }
            let text = String::from_utf8_lossy(name).into_owned();
            cx.report(attr, format!("`{text}` is a method, so testing it without calling it is always true"))
                .note(format!("call it: `{}.{text}()`", String::from_utf8_lossy(receiver.text())))
                .emit();
        }
    }
}

/// The attribute expressions a condition tests directly, through `not`, `and` and `or`.
fn operands<'a>(expr: SyntaxNode<'a>, out: &mut Vec<SyntaxNode<'a>>) {
    let expr = unparen(expr);
    match expr.kind() {
        k if k == ATTRIBUTE_EXPR => out.push(expr),
        k if k == UNARY_EXPR && expr.child_token(NOT_KW).is_some() => {
            if let Some(inner) = expr.first_child() {
                operands(inner, out);
            }
        }
        k if k == BINARY_EXPR
            && (expr.child_token(AND_KW).is_some() || expr.child_token(OR_KW).is_some()) =>
        {
            for child in expr.children() {
                operands(child, out);
            }
        }
        _ => {}
    }
}

/// Whether the body of a class binds `name` only by one `def` without decorators that
/// could make it something other than a function.
fn plain_method(class: SyntaxNode<'_>, name: &[u8]) -> bool {
    let Some(body) = class.child(BLOCK) else { return false };
    let mut defs = 0;
    for stmt in body.children() {
        match stmt.kind() {
            k if k == FUNCTION_DEF || k == CLASS_DEF => {
                if stmt.child_token(IDENT).is_some_and(|t| t.text() == name) {
                    if k == CLASS_DEF
                        || stmt.children().any(|d| d.kind() == DECORATOR)
                            && decorator_names(stmt).any(|d| !PLAIN_DECORATORS.contains(&d))
                    {
                        return false;
                    }
                    defs += 1;
                }
            }
            _ => {
                if stmt.descendants().any(|n| n.kind() == NAME && n.text() == name) {
                    return false;
                }
            }
        }
    }
    defs == 1
}

/// Whether some statement of the class assigns `x.name`, which may put a value on the
/// instance in place of the method.
fn assigned_on_instance(class: SyntaxNode<'_>, name: &[u8]) -> bool {
    class.descendants().filter(|n| [ASSIGN_STMT, ANN_ASSIGN_STMT, AUG_ASSIGN_STMT].contains(&n.kind())).any(
        |stmt| {
            let mut targets: Vec<SyntaxNode<'_>> = stmt.children().collect();
            targets.pop();
            targets
                .into_iter()
                .flat_map(|t| std::iter::once(t).chain(t.descendants()))
                .any(|t| t.kind() == ATTRIBUTE_EXPR && t.child_token(IDENT).is_some_and(|i| i.text() == name))
        },
    )
}
