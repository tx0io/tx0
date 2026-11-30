use tx0_c::kind::{
    ASSIGN_EXPR, CALL_EXPR, CAST_EXPR, DECLARATION, EQ, INIT_DECLARATOR, NAME_REF, PAREN_EXPR,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::parts::{in_block, text};
use super::{as_written, info, library_function};
use crate::facts::{Calls, char_array, function_of, mentions};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{Call, declarator_name, operation, unparen};

/// `char *p = malloc(n); strcat(p, s);` or `char buf[64]; strcat(buf, s);`: `strcat`
/// appends after the string already in the buffer, and looks for its end first. Memory from
/// `malloc` and a local array without an initializer hold no string yet, so the search reads
/// indeterminate bytes and may run past the end before it finds a zero. The first piece
/// belongs in with `strcpy`, or the buffer starts empty with `buf[0] = '\0'`.
///
/// The buffer must be a local array of characters declared without an initializer, or a
/// local pointer given the result of `malloc` or `realloc` of a null pointer. The first
/// thing that mentions it afterwards in the function must be the `strcat` or `strncat`
/// that appends to it.
pub(crate) struct AppendToUninitializedBuffer(RuleInfo);

impl AppendToUninitializedBuffer {
    pub(crate) fn new() -> Self {
        Self(info(
            "append-to-uninitialized-buffer",
            Tier::Recommended,
            Level::Warning,
            &["bug", "security", "cwe-457"],
            "a string is appended to a buffer that holds no string yet, so the search for its end reads indeterminate bytes",
        ))
    }
}

impl Default for AppendToUninitializedBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AppendToUninitializedBuffer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["strcat", "strncat"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let appends = Calls::named(cx, &[b"strcat", b"strncat"]);
        if appends.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut seen: Vec<Decl<'_>> = Vec::new();
        for append in appends {
            let Some(target) = append.arguments().and_then(|a| a.first().copied()) else { continue };
            let Some(decl) = scopes.decl_of(target).filter(|d| d.kind == DeclKind::Local) else { continue };
            if seen.contains(&decl) {
                continue;
            }
            seen.push(decl);
            let init = decl.node;
            if init.kind() != INIT_DECLARATOR
                || !init.parent().is_some_and(|d| d.kind() == DECLARATION && in_block(d))
            {
                continue;
            }
            let start = (char_array(&decl) && init.children().nth(1).is_none()).then_some(init);
            check_from(cx, &scopes, decl, start, init);
        }
    }
}

/// Looks for the first use of the buffer after the place where it holds nothing yet: its
/// declaration without an initializer, or each allocation stored in it.
fn check_from(
    cx: &mut Context<'_>,
    scopes: &Scopes<'_>,
    decl: Decl<'_>,
    start: Option<SyntaxNode<'_>>,
    init: SyntaxNode<'_>,
) {
    let Some(function) = function_of(init) else { return };
    let mut empty_from = start.map(|s| s.text_range().end);
    let mut found: Vec<(SyntaxNode<'_>, &'static str)> = Vec::new();
    for node in function.descendants().filter(|n| n.text_range().start >= init.text_range().start) {
        if node.kind() == CALL_EXPR && fresh_allocation(scopes, node, decl) {
            empty_from = Some(node.text_range().end);
            continue;
        }
        let Some(from) = empty_from else { continue };
        if node.text_range().start < from
            || node.kind() != NAME_REF
            || !mentions(scopes, node, decl)
            || null_check(node)
        {
            continue;
        }
        empty_from = None;
        let Some(call) = node.parent().and_then(SyntaxNode::parent).and_then(Call::of) else { continue };
        let appends = (call.name() == b"strcat" || call.name() == b"strncat")
            && library_function(scopes, call.name())
            && call.arguments().and_then(|a| a.first().copied()).is_some_and(|a| a == node);
        if appends && as_written(scopes, call.node) {
            found.push((
                call.node,
                if start.is_some() { "declared without an initializer" } else { "allocated" },
            ));
        }
    }
    for (call, how) in found {
        let name = text(decl.name);
        cx.report(call, format!("`{name}` holds no string yet when this appends to it"))
            .label(decl.node, how)
            .note(format!("copy the first piece with `strcpy`, or start with `{name}[0] = '\\0'`"))
            .emit();
    }
}

/// Whether a call is `malloc(...)` or `realloc(NULL, ...)` whose result is stored in the
/// variable by an initializer or a plain assignment.
fn fresh_allocation(scopes: &Scopes<'_>, call: SyntaxNode<'_>, decl: Decl<'_>) -> bool {
    let Some(c) = Call::of(call) else { return false };
    let fresh = match c.name() {
        b"malloc" => true,
        b"realloc" => c
            .arguments()
            .and_then(|a| a.first().copied())
            .is_some_and(|a| unparen(a).text() == b"NULL" || crate::facts::constant(a) == Some(0)),
        _ => false,
    };
    if !fresh || !library_function(scopes, c.name()) {
        return false;
    }
    let mut value = call;
    let Some(mut parent) = value.parent() else { return false };
    while parent.kind() == PAREN_EXPR || parent.kind() == CAST_EXPR {
        value = parent;
        let Some(next) = value.parent() else { return false };
        parent = next;
    }
    if parent.kind() == ASSIGN_EXPR && parent.child_token(EQ).is_some() {
        return operation(parent).is_some_and(|o| {
            o.right == value && unparen(o.left).kind() == NAME_REF && scopes.decl_of(o.left) == Some(decl)
        });
    }
    parent.kind() == INIT_DECLARATOR
        && parent.first_child().and_then(declarator_name).and_then(|n| scopes.declared(n)) == Some(decl)
}

/// Whether a name is only tested for being a null pointer: `!p`, `p == NULL`, `p != 0` or
/// the whole condition of an `if` or loop.
fn null_check(name: SyntaxNode<'_>) -> bool {
    let mut node = name;
    while let Some(parent) = node.parent().filter(|p| p.kind() == PAREN_EXPR) {
        node = parent;
    }
    let Some(parent) = node.parent() else { return false };
    let kind = parent.kind();
    if kind == tx0_c::kind::PREFIX_EXPR {
        return parent.child_token(tx0_c::kind::BANG).is_some();
    }
    if kind == tx0_c::kind::BINARY_EXPR {
        return operation(parent).is_some_and(|o| {
            let other = if o.left == node { o.right } else { o.left };
            (o.op() == tx0_c::kind::EQ2 || o.op() == tx0_c::kind::NEQ)
                && (unparen(other).text() == b"NULL" || crate::facts::constant(other) == Some(0))
        });
    }
    [tx0_c::kind::IF_STMT, tx0_c::kind::WHILE_STMT].contains(&kind)
}
