use tx0_c::kind::{
    ASSIGN_EXPR, CONST_KW, DECLARATION, EQ, FIELD_EXPR, INDEX_EXPR, INIT_DECLARATOR, LITERAL, MINUS2,
    NAME_REF, PLUS2, POINTER_DECLARATOR, POSTFIX_EXPR, PREFIX_EXPR, SPECIFIERS, STAR, STRING_LITERAL,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function};
use crate::facts::{address_taken, changes, function_of, name_of, refers_to};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{Call, unparen};

/// `char *s = "name"; s[0] = 'N';`: string literals may be kept in read-only memory and
/// shared, and writing to one is undefined; the program crashes or changes every use of the
/// same text. `char s[] = "name";` makes a copy that can be written.
///
/// The pointer must be a local variable initialized with a string literal and never
/// changed or given away by its address in the function; a write is an assignment,
/// increment or decrement through it, or a call of `strcpy`, `strcat`, `memcpy`, `memset`,
/// `sprintf` or `strncpy` with it as the destination.
pub(crate) struct StringLiteralWrite(RuleInfo);

impl StringLiteralWrite {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-literal-write",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "memory of a string literal is written through a pointer to it",
        ))
    }
}

impl Default for StringLiteralWrite {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringLiteralWrite {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[INIT_DECLARATOR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for init in cx.nodes_of(INIT_DECLARATOR) {
            if !string_pointer(init) {
                continue;
            }
            let Some(function) = function_of(init) else { continue };
            let Some(decl) = function
                .descendants()
                .filter(|n| n.kind() == NAME_REF)
                .find_map(|n| scopes.decl_of(n).filter(|d| d.node == init))
            else {
                continue;
            };
            if decl.kind != DeclKind::Local || !decl.certain() || address_taken(&scopes, function, decl) {
                continue;
            }
            let Some(body) = function.children().last() else { continue };
            if changes(&scopes, body, decl) && !only_writes_through(&scopes, body, decl) {
                continue;
            }
            let Some(write) = body.descendants().find(|n| writes_through(&scopes, *n, decl)) else {
                continue;
            };
            if !as_written(&scopes, write) {
                continue;
            }
            let name = name_of(decl.name);
            cx.report(write, format!("this writes to the string literal `{name}` points to"))
                .label(init, "points to a string literal")
                .note("string literals may be read-only; declare an array, `char name[] = \"...\"`, to get a copy")
                .emit();
        }
    }
}

/// Whether a declarator declares a plain pointer to non-const `char` initialized with a
/// string literal.
fn string_pointer(init: SyntaxNode<'_>) -> bool {
    let Some(declarator) = init.first_child().filter(|d| d.kind() == POINTER_DECLARATOR) else {
        return false;
    };
    if declarator.children().next().is_none_or(|c| c.kind() != tx0_c::kind::NAME) {
        return false;
    }
    if init.child_token(EQ).is_none() {
        return false;
    }
    let Some(value) = init.children().last().map(unparen) else { return false };
    let literal = value.kind() == LITERAL
        && value.first_token().is_some_and(|t| t.kind() == STRING_LITERAL && t.text().starts_with(b"\""));
    let specifiers = init.parent().filter(|p| p.kind() == DECLARATION).and_then(|d| d.child(SPECIFIERS));
    let plain_char = specifiers.is_some_and(|s| {
        s.children().next().is_none()
            && s.child_tokens().any(|t| t.kind() == tx0_c::kind::CHAR_KW)
            && !s.child_tokens().any(|t| t.kind() == CONST_KW)
    });
    literal && plain_char && !declarator.child_tokens().any(|t| t.kind() == CONST_KW)
}

/// The place written to, if a node is an expression that writes through the pointer.
fn writes_through(scopes: &Scopes<'_>, node: SyntaxNode<'_>, decl: Decl<'_>) -> bool {
    let target = match node.kind() {
        k if k == ASSIGN_EXPR => node.first_child(),
        k if k == POSTFIX_EXPR || k == PREFIX_EXPR => node
            .child_tokens()
            .any(|t| t.kind() == PLUS2 || t.kind() == MINUS2)
            .then(|| node.first_child())
            .flatten(),
        _ => None,
    };
    if let Some(target) = target.map(unparen) {
        return through(scopes, target, decl);
    }
    let Some(call) = Call::of(node) else { return false };
    let names: [&[u8]; 6] = [b"strcpy", b"strcat", b"memcpy", b"memset", b"sprintf", b"strncpy"];
    names.contains(&call.name())
        && library_function(scopes, call.name())
        && call
            .arguments()
            .and_then(|a| a.first().copied())
            .is_some_and(|a| refers_to(scopes, unparen(a), decl))
}

/// Whether a place is memory reached through the pointer: `*s`, `s[i]`, `*(s + i)`.
fn through(scopes: &Scopes<'_>, place: SyntaxNode<'_>, decl: Decl<'_>) -> bool {
    let base = match place.kind() {
        k if k == INDEX_EXPR => place.first_child(),
        k if k == PREFIX_EXPR && place.child_token(STAR).is_some() => place.first_child(),
        k if k == FIELD_EXPR => return false,
        _ => return false,
    };
    let Some(base) = base.map(unparen) else { return false };
    if refers_to(scopes, base, decl) {
        return true;
    }
    crate::syntax::operation(base).is_some_and(|o| refers_to(scopes, unparen(o.left), decl))
}

/// Whether every change of the pointer in the body is a write through it, as `*s++ = c`
/// is not: there the pointer itself moves.
fn only_writes_through(scopes: &Scopes<'_>, body: SyntaxNode<'_>, decl: Decl<'_>) -> bool {
    body.descendants().all(|n| {
        let own = match n.kind() {
            k if k == ASSIGN_EXPR => n.first_child(),
            k if k == POSTFIX_EXPR || k == PREFIX_EXPR => n
                .child_tokens()
                .any(|t| [PLUS2, MINUS2, tx0_c::kind::AMP].contains(&t.kind()))
                .then(|| n.first_child())
                .flatten(),
            _ => None,
        };
        own.map(unparen).is_none_or(|t| !refers_to(scopes, t, decl) && t.text() != decl.name.text())
    })
}
