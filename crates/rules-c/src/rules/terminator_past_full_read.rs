use tx0_c::kind::{
    AMP, ASSIGN_EXPR, BINARY_EXPR, CAST_EXPR, EQ, INDEX_EXPR, INIT_DECLARATOR, LITERAL, MINUS2, PAREN_EXPR,
    PLUS2, POSTFIX_EXPR, PREFIX_EXPR,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::parts::{relational, text};
use super::sizeof_pointer_length::sizeof_operand;
use super::{as_written, info, library_function};
use crate::facts::{Calls, array_length, char_array, constant, function_of};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{declarator_name, operation, unparen};

/// `n = read(fd, buf, sizeof buf); buf[n] = '\0';`: the call may fill the whole buffer, and
/// then `n` is the size of the array and the terminating zero is written one past its end.
/// `readlink`, which never terminates what it writes, is the classic case. Reading one byte
/// less, `sizeof buf - 1`, leaves room for the zero.
///
/// The buffer must be an array of characters declared in the file, not a parameter, and the
/// size given to the call exactly its size. The count must be stored in a variable, and the
/// zero written at that variable as the index before the variable changes. A comparison of
/// the count with anything but zero or a negative constant between the call and the write,
/// or a call that is given the count, as a macro that asserts its value, counts as a check
/// of the length, and the code is left alone.
pub(crate) struct TerminatorPastFullRead(RuleInfo);

impl TerminatorPastFullRead {
    pub(crate) fn new() -> Self {
        Self(info(
            "terminator-past-full-read",
            Tier::Recommended,
            Level::Warning,
            &["bug", "security", "cwe-193"],
            "a byte is stored at the count a read returned, which is one past the buffer when the read filled it",
        ))
    }
}

impl Default for TerminatorPastFullRead {
    fn default() -> Self {
        Self::new()
    }
}

/// Functions that read into a buffer and return the number of bytes read: the name, the
/// position of the buffer and the position of its size.
const READERS: &[(&[u8], usize, usize)] = &[
    (b"read", 1, 2),
    (b"pread", 1, 2),
    (b"recv", 1, 2),
    (b"recvfrom", 1, 2),
    (b"readlink", 1, 2),
    (b"readlinkat", 2, 3),
    (b"fread", 0, 2),
];

impl Rule for TerminatorPastFullRead {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let names: Vec<&[u8]> = READERS.iter().map(|r| r.0).collect();
        for call in Calls::named(cx, &names) {
            let Some(&(name, buffer, size)) = READERS.iter().find(|r| r.0 == call.name()) else { continue };
            if !library_function(&scopes, name) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let (Some(&buffer), Some(&size)) = (args.get(buffer), args.get(size)) else { continue };
            // `fread` returns a count of elements, which is a count of bytes for elements of one.
            if name == b"fread" && args.get(1).and_then(|a| constant(*a)) != Some(1) {
                continue;
            }
            let Some(array) = scopes.decl_of(buffer) else { continue };
            if array.kind == DeclKind::Parameter || !char_array(&array) || !whole_size(&scopes, size, &array)
            {
                continue;
            }
            let Some(count) = count_variable(&scopes, call.node) else { continue };
            if checked_around(call.node) {
                continue;
            }
            let Some(function) = function_of(call.node) else { continue };
            let Some(write) = terminator_write(&scopes, function, call.node, array, count) else { continue };
            if !as_written(&scopes, call.node) || !as_written(&scopes, write) {
                continue;
            }
            let (buf, n, callee) = (text(array.name), text(count.name), String::from_utf8_lossy(name));
            cx.report(
                write,
                format!("`{buf}[{n}]` is one past the end of `{buf}` when `{callee}` fills all of it"),
            )
            .label(call.node, format!("`{callee}` may read `sizeof {buf}` bytes"))
            .note(format!("read at most `sizeof {buf} - 1` bytes to leave room for the terminating zero"))
            .emit();
        }
    }
}

/// Whether a size is the whole size of the array: `sizeof buf`, or its length as a literal.
fn whole_size(scopes: &Scopes<'_>, size: SyntaxNode<'_>, array: &Decl<'_>) -> bool {
    if let Some(operand) = sizeof_operand(size) {
        return scopes.decl_of(operand) == Some(*array);
    }
    unparen(size).kind() == LITERAL
        && array_length(array).is_some_and(|length| constant(size) == Some(i128::from(length)))
}

/// The variable the result of a call is stored in, by an assignment or an initializer,
/// through parentheses and casts.
fn count_variable<'a>(scopes: &Scopes<'a>, call: SyntaxNode<'_>) -> Option<Decl<'a>> {
    let mut value = call;
    let mut parent = value.parent()?;
    while parent.kind() == PAREN_EXPR || parent.kind() == CAST_EXPR {
        value = parent;
        parent = value.parent()?;
    }
    if parent.kind() == ASSIGN_EXPR && parent.child_token(EQ).is_some() {
        let op = operation(parent)?;
        if op.right != value {
            return None;
        }
        return scopes.decl_of(op.left).filter(|d| matches!(d.kind, DeclKind::Local | DeclKind::Parameter));
    }
    if parent.kind() == INIT_DECLARATOR {
        let declarator = parent.first_child()?;
        let name = declarator_name(declarator)?;
        return scopes.declared(name).filter(|d| d.kind == DeclKind::Local);
    }
    None
}

/// Whether the expression around the call compares the count with a bound, as
/// `(n = read(...)) < (ssize_t)sizeof buf` does.
fn checked_around(call: SyntaxNode<'_>) -> bool {
    for ancestor in call.ancestors() {
        if crate::syntax::is_statement(ancestor.kind()) || ancestor.kind() == tx0_c::kind::DECLARATION {
            break;
        }
        if ancestor.kind() == BINARY_EXPR
            && let Some(op) = operation(ancestor)
            && is_comparison(op.op())
        {
            let other = if op.left.text_range().end <= call.text_range().start
                || op.left.text_range().start >= call.text_range().end
            {
                op.left
            } else {
                op.right
            };
            if !harmless_bound(other) {
                return true;
            }
        }
    }
    false
}

/// Whether a node itself changes the variable: assigns it, increments or decrements it, or
/// takes its address.
fn changes_here(scopes: &Scopes<'_>, node: SyntaxNode<'_>, decl: Decl<'_>) -> bool {
    let target = match node.kind() {
        k if k == ASSIGN_EXPR => node.first_child(),
        k if k == PREFIX_EXPR || k == POSTFIX_EXPR => node
            .child_tokens()
            .any(|t| [PLUS2, MINUS2, AMP].contains(&t.kind()))
            .then(|| node.first_child())
            .flatten(),
        _ => None,
    };
    target.is_some_and(|t| scopes.decl_of(t) == Some(decl))
}

/// Whether an operator compares.
fn is_comparison(kind: tx0_syntax::SyntaxKind) -> bool {
    relational(kind) || kind == tx0_c::kind::EQ2 || kind == tx0_c::kind::NEQ
}

/// An expression without the parentheses and casts around it.
fn bare(expr: SyntaxNode<'_>) -> SyntaxNode<'_> {
    let mut node = unparen(expr);
    while node.kind() == CAST_EXPR {
        let Some(inner) = node.children().last() else { break };
        node = unparen(inner);
    }
    node
}

/// Whether a bound says nothing about the upper end of the count: zero or a negative
/// constant, as in `n > 0` or `n == -1`.
fn harmless_bound(bound: SyntaxNode<'_>) -> bool {
    let bound = unparen(bound);
    let literal = bound.kind() == LITERAL
        || (bound.kind() == PREFIX_EXPR && bound.first_child().is_some_and(|c| unparen(c).kind() == LITERAL));
    literal && constant(bound).is_some_and(|v| v <= 0)
}

/// The first `array[count] = ...` after the call in the function, if the count neither
/// changes nor is compared with a bound before it.
fn terminator_write<'a>(
    scopes: &Scopes<'_>,
    function: SyntaxNode<'a>,
    call: SyntaxNode<'_>,
    array: Decl<'_>,
    count: Decl<'_>,
) -> Option<SyntaxNode<'a>> {
    let after = call.text_range().end;
    let mut nodes = function.descendants().skip_while(|n| n.text_range().start < after);
    let mut between: Vec<SyntaxNode<'a>> = Vec::new();
    let write = loop {
        let node = nodes.next()?;
        if node.kind() == INDEX_EXPR
            && node.first_child().is_some_and(|b| scopes.decl_of(b) == Some(array))
            && node.children().nth(1).is_some_and(|i| scopes.decl_of(i) == Some(count))
            && node.parent().is_some_and(|p| {
                p.kind() == ASSIGN_EXPR && p.child_token(EQ).is_some() && p.first_child() == Some(node)
            })
        {
            break node;
        }
        between.push(node);
    };
    for node in between {
        if node.kind() == BINARY_EXPR
            && let Some(op) = operation(node)
            && is_comparison(op.op())
        {
            let (left, right) = (scopes.decl_of(bare(op.left)), scopes.decl_of(bare(op.right)));
            if (left == Some(count) && !harmless_bound(op.right))
                || (right == Some(count) && !harmless_bound(op.left))
            {
                return None;
            }
        }
        if changes_here(scopes, node, count) {
            return None;
        }
        // A call given the count may check it, as a macro that asserts its value does.
        if node.kind() == tx0_c::kind::CALL_EXPR
            && node
                .child(tx0_c::kind::ARG_LIST)
                .is_some_and(|a| a.tokens().any(|t| t.text() == count.name.text()))
        {
            return None;
        }
    }
    Some(write)
}
