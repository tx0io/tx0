use tx0_c::kind::{ASSIGN_EXPR, CALL_EXPR, EQ, INDEX_EXPR, LITERAL, NAME_REF, PREFIX_EXPR, STAR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::parts::text;
use super::sizeof_pointer_length::sizeof_operand;
use super::{as_written, info, library_function};
use crate::facts::{Calls, array_length, char_array, constant, function_of};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{Call, unparen};

/// `strncpy(name, src, sizeof name);` and nothing after it that writes into `name`: when
/// `src` is as long as the array or longer, `strncpy` fills all of it and writes no
/// terminating zero, and the next use of `name` as a string reads past its end. Copying
/// `sizeof name - 1` characters into a zeroed array, or storing a zero into the last
/// element afterwards, keeps it a string.
///
/// The destination must be an array of characters declared in the file, not a parameter
/// or a field, the source not a string literal, and the limit exactly its size, as `sizeof` of it or its length as a literal.
/// Any store into an element of the array or through it after the call in the function, or
/// any later call that is given the array with its size, counts as terminating it.
pub(crate) struct StrncpyFillsWholeArray(RuleInfo);

impl StrncpyFillsWholeArray {
    pub(crate) fn new() -> Self {
        Self(info(
            "strncpy-fills-whole-array",
            Tier::Strict,
            Level::Warning,
            &["bug", "security", "cwe-170"],
            "`strncpy` may fill a whole array and leave it without a terminating zero, and nothing terminates it after",
        ))
    }
}

impl Default for StrncpyFillsWholeArray {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StrncpyFillsWholeArray {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["strncpy"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = Calls::named(cx, &[b"strncpy"]);
        if calls.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in calls {
            if !library_function(&scopes, b"strncpy") {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let [destination, source, limit] = args.as_slice() else { continue };
            if literal_source(*source) {
                continue;
            }
            if unparen(*destination).kind() != NAME_REF {
                continue;
            }
            let Some(array) = scopes.decl_of(*destination) else { continue };
            if !matches!(array.kind, DeclKind::Local | DeclKind::StaticLocal | DeclKind::Global)
                || !char_array(&array)
            {
                continue;
            }
            if !whole_size(&scopes, *limit, &array) {
                continue;
            }
            let Some(function) = function_of(call.node) else { continue };
            if terminated_after(&scopes, function, call.node, array) || !as_written(&scopes, call.node) {
                continue;
            }
            let name = text(array.name);
            cx.report(
                call.node,
                format!("`strncpy` leaves `{name}` without a terminating zero when the source fills it"),
            )
            .label(array.node, "declared here")
            .note(format!("copy at most `sizeof {name} - 1` characters and store a zero in the last element"))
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

/// Whether anything after the call in the function may terminate the array: a store into
/// one of its elements or through it, or a call that is given it together with its size.
fn terminated_after(
    scopes: &Scopes<'_>,
    function: SyntaxNode<'_>,
    call: SyntaxNode<'_>,
    array: Decl<'_>,
) -> bool {
    let after = call.text_range().end;
    function.descendants().skip_while(|n| n.text_range().start < after).any(|n| {
        let kind = n.kind();
        if kind == ASSIGN_EXPR {
            let Some(target) = n.first_child().map(unparen) else { return false };
            let base = if target.kind() == INDEX_EXPR
                || (target.kind() == PREFIX_EXPR && target.child_token(STAR).is_some())
            {
                target.first_child()
            } else {
                None
            };
            return n.child_token(EQ).is_some()
                && base.is_some_and(|b| unparen(b).descendants().any(|d| scopes.decl_of(d) == Some(array)));
        }
        if let Some(other) = Call::of(n) {
            return other.arguments().is_some_and(|a| {
                a.iter().any(|x| scopes.decl_of(*x) == Some(array))
                    && a.iter().any(|x| sizeof_operand(*x).is_some_and(|o| scopes.decl_of(o) == Some(array)))
            });
        }
        false
    })
}

/// Whether the source is a string literal, or a choice between literals, whose length the
/// code knows.
fn literal_source(source: SyntaxNode<'_>) -> bool {
    let source = unparen(source);
    if source.kind() == tx0_c::kind::CONDITIONAL_EXPR {
        return source.children().skip(1).all(literal_source);
    }
    source.kind() == LITERAL || source.kind() == tx0_c::kind::STRING_CONCAT
}
