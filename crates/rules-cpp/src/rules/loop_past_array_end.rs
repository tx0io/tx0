use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{BINARY_EXPR, DECLARATION, FOR_STMT, INDEX_EXPR, LT_EQ};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::facts::{array_length, changes, constant, name_of, refers_to};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{operation, unparen};

/// `for (i = 0; i <= 10; i++) buf[i] = 0;` with `buf` declared with 10 elements: the last
/// step reads or writes `buf[10]`, one past the end. `<` was meant.
///
/// The bound must be the literal length of an array the file declares, not a parameter,
/// the body must index that array with the loop variable alone, and must not change the
/// loop variable itself.
pub(crate) struct LoopPastArrayEnd(RuleInfo);

impl LoopPastArrayEnd {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-past-array-end",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-193"],
            "a loop over an array runs one step past its end because its condition uses `<=`",
        ))
    }
}

impl Default for LoopPastArrayEnd {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopPastArrayEnd {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(condition) = condition(stmt) else { continue };
            let Some(op) =
                operation(condition).filter(|o| condition.kind() == BINARY_EXPR && o.op() == LT_EQ)
            else {
                continue;
            };
            let Some(counter) = scopes.decl_of(op.left) else { continue };
            let Some(bound) = constant(op.right) else { continue };
            let Some(body) = stmt.children().last() else { continue };
            let Some((array, length)) = indexed_array(&scopes, body, counter) else { continue };
            if i128::from(length) != bound || changes(&scopes, body, counter) || !as_written(&scopes, stmt) {
                continue;
            }
            let name = name_of(array.name);
            let variable = name_of(counter.name);
            cx.report(condition, format!("`{variable}` reaches {bound}, one past the end of `{name}`"))
                .label(array.node, format!("declared with {length} elements"))
                .note("the last element has the index one less than the length; `<` was probably meant")
                .emit();
        }
    }
}

/// The condition of a `for` statement: the expression between its two semicolons.
fn condition(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut semicolons = 0;
    let mut first_is_declaration = false;
    for element in stmt.elements() {
        match element {
            tx0_syntax::Element::Token(t) if t.kind() == tx0_cpp::kind::SEMICOLON => semicolons += 1,
            tx0_syntax::Element::Node(n)
                if semicolons == 0 && (n.kind() == DECLARATION || n.kind() == tx0_cpp::kind::EXPR_STMT) =>
            {
                first_is_declaration = true;
            }
            tx0_syntax::Element::Node(n) if semicolons == 1 || (first_is_declaration && semicolons == 0) => {
                return Some(unparen(n));
            }
            _ => {}
        }
    }
    None
}

/// The array the body indexes with the loop variable alone, with its literal length.
fn indexed_array<'a>(
    scopes: &Scopes<'a>,
    body: SyntaxNode<'_>,
    counter: Decl<'_>,
) -> Option<(Decl<'a>, u64)> {
    body.descendants().filter(|n| n.kind() == INDEX_EXPR).find_map(|index| {
        let mut parts = index.children();
        let base = parts.next()?;
        let position = unparen(parts.next()?);
        if !refers_to(scopes, position, counter) {
            return None;
        }
        let decl = scopes.decl_of(base)?;
        if decl.kind == DeclKind::Parameter || !decl.is_object() {
            return None;
        }
        Some((decl, array_length(&decl)?))
    })
}
