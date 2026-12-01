use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    AMP, ARRAY_TYPE, ASSIGN_STMT, BLOCK, CALL_EXPR, COLON_EQ, EXPR_LIST, FIELD_DECL, FOR_STMT, IDENT,
    INC_DEC_STMT, MAP_TYPE, NAME, RANGE_CLAUSE, SELECTOR_EXPR, SLICE_TYPE, STRUCT_TYPE, TYPE_NAME, TYPE_SPEC,
    UNARY_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Decl, Scopes, Target};
use crate::syntax::unparen;

/// ```go
/// for _, item := range items {
///     item.Count = 0
/// }
/// ```
/// The value variable of a `range` loop holds a copy of each element, so assigning to one
/// of its fields changes the copy, which is dropped at the end of the iteration, and
/// `items` stays as it was. `items[i].Count = 0`, with the index, changes the element.
///
/// Reported is an assignment, `++` or `--` to a field of the value variable of a `range`
/// over a local variable or parameter declared as a slice, array or map of a struct type
/// declared in the file, not a pointer, to a field the struct declares itself rather than
/// one promoted from an embedded type, when the loop body uses the variable only to read
/// and write its fields, never reads the field it writes, and calls no method on it.
pub(crate) struct RangeValueFieldWrite(RuleInfo);

impl RangeValueFieldWrite {
    pub(crate) fn new() -> Self {
        Self(info(
            "range-value-field-write",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a field of the copy that a `range` loop gives is changed, which leaves the element as it was",
        ))
    }
}

impl Default for RangeValueFieldWrite {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RangeValueFieldWrite {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[RANGE_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for clause in cx.nodes_of(RANGE_CLAUSE) {
            if clause.child_token(COLON_EQ).is_none() {
                continue;
            }
            let Some(names) = clause.first_child().filter(|n| n.kind() == EXPR_LIST) else { continue };
            let Some(value) = names.children().nth(1).filter(|v| v.kind() == NAME && v.text() != b"_") else {
                continue;
            };
            let Some(ranged) = clause.children().last().map(unparen).filter(|r| r.kind() == NAME) else {
                continue;
            };
            let Some(body) = clause.parent().filter(|f| f.kind() == FOR_STMT).and_then(|f| f.child(BLOCK))
            else {
                continue;
            };
            let name = value.text();
            if !only_fields(body, name) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(fields) = struct_of(scopes, ranged) else { continue };
            for stmt in body.descendants() {
                let target = match stmt.kind() {
                    k if k == ASSIGN_STMT => stmt.first_child().and_then(SyntaxNode::first_child),
                    k if k == INC_DEC_STMT => stmt.first_child(),
                    _ => None,
                };
                let Some(target) = target.map(unparen) else { continue };
                if !field_of(target, name) || !declared_in(fields, target) || read(body, target) {
                    continue;
                }
                let shown = String::from_utf8_lossy(name).into_owned();
                cx.report(
                    target,
                    format!("`{}` changes a copy of the element, not the element", cx.text_of(target)),
                )
                .note(format!("`{shown}` is a copy; index the collection to change the element"))
                .emit();
            }
        }
    }
}

/// Whether every use of `name` in the body is the base of a field selector that is not
/// called or addressed.
fn only_fields(body: SyntaxNode<'_>, name: &[u8]) -> bool {
    body.descendants().filter(|n| n.kind() == NAME && n.text() == name).all(|n| {
        let Some(selector) = n.parent().filter(|p| p.kind() == SELECTOR_EXPR && p.first_child() == Some(n))
        else {
            return false;
        };
        let parent = selector.parent();
        let called = parent.is_some_and(|p| p.kind() == CALL_EXPR && p.first_child() == Some(selector));
        let addressed = parent.is_some_and(|p| p.kind() == UNARY_EXPR && p.child_token(AMP).is_some());
        !called && !addressed
    })
}

/// The struct type of the elements of a variable declared as a slice, array or map of a
/// struct type declared in this file.
fn struct_of<'a>(scopes: &Scopes<'a>, ranged: SyntaxNode<'_>) -> Option<SyntaxNode<'a>> {
    let Target::Decl(Decl { ty: Some(ty), .. }) = scopes.resolve(ranged) else { return None };
    if ![SLICE_TYPE, ARRAY_TYPE, MAP_TYPE].contains(&ty.kind()) {
        return None;
    }
    let element = ty.children().last().filter(|e| e.kind() == TYPE_NAME)?;
    let Target::Decl(Decl { node, .. }) = scopes.resolve_type_name(element) else { return None };
    if node.kind() != TYPE_SPEC {
        return None;
    }
    node.children().last().filter(|t| t.kind() == STRUCT_TYPE)
}

/// Whether the field that `target` writes is declared in the struct itself, not promoted
/// from an embedded type, which may be a pointer shared by every copy.
fn declared_in(fields: SyntaxNode<'_>, target: SyntaxNode<'_>) -> bool {
    let Some(field) = target.child_token(IDENT) else { return false };
    // Named fields are identifiers of the declaration itself; an embedded type's name is
    // inside its type name.
    fields
        .children()
        .filter(|f| f.kind() == FIELD_DECL)
        .any(|decl| decl.child_tokens().any(|t| t.kind() == IDENT && t.text() == field.text()))
}

/// Whether an expression is `name.field`.
fn field_of(expr: SyntaxNode<'_>, name: &[u8]) -> bool {
    expr.kind() == SELECTOR_EXPR && expr.first_child().is_some_and(|b| b.kind() == NAME && b.text() == name)
}

/// Whether the body reads the field that `target` writes anywhere other than as the
/// target of an assignment or `++`.
fn read(body: SyntaxNode<'_>, target: SyntaxNode<'_>) -> bool {
    let field = target.text();
    body.descendants().filter(|n| n.kind() == SELECTOR_EXPR && n.text() == field).any(|n| {
        let written = n.parent().is_some_and(|p| {
            p.kind() == INC_DEC_STMT
                || (p.kind() == EXPR_LIST
                    && p.parent().is_some_and(|s| s.kind() == ASSIGN_STMT && s.first_child() == Some(p)))
        });
        !written
    })
}
