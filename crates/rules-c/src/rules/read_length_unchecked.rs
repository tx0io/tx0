use tx0_c::kind::{
    AMP2, ASSIGN_EXPR, BANG, BINARY_EXPR, CALL_EXPR, CAST_EXPR, CONDITIONAL_EXPR, DO_STMT, EQ, FOR_STMT,
    IF_STMT, INIT_DECLARATOR, NAME_REF, PAREN_EXPR, PIPE2, PREFIX_EXPR, SWITCH_STMT, WHILE_STMT,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::parts::{relational, text};
use super::{as_written, info, library_function};
use crate::facts::{Calls, function_of};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{Call, declarator_name, is_statement, operation};

/// `n = read(fd, buf, sizeof buf); memcpy(out, buf, n);`: `read` returns -1 when it fails,
/// and as a length -1 becomes the largest `size_t`, so the copy runs over everything after
/// the buffers. The result must be tested before it is used as a length.
///
/// The result of `read`, `pread`, `recv`, `recvfrom`, `recvmsg`, `readlink` or `readlinkat`
/// must be stored in a local variable, and the first use of the variable after the call must
/// be the length given to `memcpy`, `memmove`, `memset`, `memcmp`, `write`, `send`,
/// `fwrite` or `malloc`. Any other first use, a test above all, leaves the code alone, and
/// so does a test around the call itself.
pub(crate) struct ReadLengthUnchecked(RuleInfo);

impl ReadLengthUnchecked {
    pub(crate) fn new() -> Self {
        Self(info(
            "read-length-unchecked",
            Tier::Strict,
            Level::Warning,
            &["bug", "security", "cwe-787"],
            "the count a read returns is used as a length before it is tested, though it is -1 when the read fails",
        ))
    }
}

impl Default for ReadLengthUnchecked {
    fn default() -> Self {
        Self::new()
    }
}

/// The functions that return a count of bytes or -1.
const READERS: &[&[u8]] = &[b"read", b"pread", b"recv", b"recvfrom", b"recvmsg", b"readlink", b"readlinkat"];

/// The functions that take a length, with its position.
const SIZED: &[(&[u8], usize)] = &[
    (b"memcpy", 2),
    (b"memmove", 2),
    (b"memset", 2),
    (b"memcmp", 2),
    (b"write", 2),
    (b"send", 2),
    (b"fwrite", 2),
    (b"malloc", 0),
];

impl Rule for ReadLengthUnchecked {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["read", "recv"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = Calls::named(cx, READERS);
        if calls.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in calls {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some((count, store)) = stored_in(&scopes, call.node) else { continue };
            if tested_around(store) {
                continue;
            }
            let Some(function) = function_of(call.node) else { continue };
            let Some((use_call, name)) = first_use_as_length(&scopes, function, store, count) else {
                continue;
            };
            if !as_written(&scopes, call.node) || !as_written(&scopes, use_call) {
                continue;
            }
            let (n, reader) = (text(count.name), String::from_utf8_lossy(call.name()));
            cx.report(
                use_call,
                format!("`{n}` is -1 if `{reader}` failed, and `{name}` takes it as a length"),
            )
            .label(call.node, "may return -1")
            .note(format!("test `{n}` for a failure before using it"))
            .emit();
        }
    }
}

/// The local variable the result of a call is stored in, and the assignment or
/// initializer that stores it.
fn stored_in<'a, 's>(scopes: &Scopes<'s>, call: SyntaxNode<'a>) -> Option<(Decl<'s>, SyntaxNode<'a>)> {
    let mut value = call;
    let mut parent = value.parent()?;
    while parent.kind() == PAREN_EXPR || parent.kind() == CAST_EXPR {
        value = parent;
        parent = value.parent()?;
    }
    let decl = if parent.kind() == ASSIGN_EXPR && parent.child_token(EQ).is_some() {
        let op = operation(parent)?;
        if op.right != value {
            return None;
        }
        scopes.decl_of(op.left)?
    } else if parent.kind() == INIT_DECLARATOR {
        scopes.declared(declarator_name(parent.first_child()?)?)?
    } else {
        return None;
    };
    (decl.kind == DeclKind::Local).then_some((decl, parent))
}

/// Whether the expression around the store tests its value, as
/// `(n = read(...)) > 0` does, or is a condition.
fn tested_around(store: SyntaxNode<'_>) -> bool {
    let mut node = store;
    while let Some(parent) = node.parent() {
        if is_statement(parent.kind()) {
            let kind = parent.kind();
            return [IF_STMT, WHILE_STMT, DO_STMT, SWITCH_STMT].contains(&kind)
                || (kind == FOR_STMT
                    && super::parts::for_parts(parent).is_some_and(|p| p.condition == Some(node)));
        }
        if decides(parent, node) {
            return true;
        }
        node = parent;
    }
    false
}

/// Whether a parent uses the value of a child to decide: compares it, negates it, joins it
/// with `&&` or `||` or chooses by it.
fn decides(parent: SyntaxNode<'_>, child: SyntaxNode<'_>) -> bool {
    match parent.kind() {
        k if k == BINARY_EXPR => operation(parent).is_some_and(|o| {
            let op = o.op();
            relational(op) || op == tx0_c::kind::EQ2 || op == tx0_c::kind::NEQ || op == AMP2 || op == PIPE2
        }),
        k if k == PREFIX_EXPR => parent.child_token(BANG).is_some(),
        k if k == CONDITIONAL_EXPR => parent.first_child() == Some(child),
        _ => false,
    }
}

/// The call that takes the count as a length, if that is the first use of the count after
/// the store in the function, with the name of the function.
fn first_use_as_length<'a>(
    scopes: &Scopes<'_>,
    function: SyntaxNode<'a>,
    store: SyntaxNode<'_>,
    count: Decl<'_>,
) -> Option<(SyntaxNode<'a>, String)> {
    let after = store.text_range().end;
    let first = function
        .descendants()
        .skip_while(|n| n.text_range().start < after)
        .find(|n| n.kind() == NAME_REF && scopes.decl_of(*n) == Some(count))?;
    let args = first.parent().filter(|p| p.kind() == tx0_c::kind::ARG_LIST)?;
    let call = Call::of(args.parent()?)?;
    let &(name, position) = SIZED.iter().find(|s| s.0 == call.name())?;
    if !library_function(scopes, name) || call.arguments()?.get(position) != Some(&first) {
        return None;
    }
    Some((call.node, String::from_utf8_lossy(name).into_owned()))
}
