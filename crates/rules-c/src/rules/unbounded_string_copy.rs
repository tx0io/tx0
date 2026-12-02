use tx0_c::kind::{CALL_EXPR, FOR_STMT, FUNCTION_DEF, IF_STMT, NAME_REF, WHILE_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function};
use crate::facts::{Calls, array_length, char_array};
use crate::scope::{DeclKind, Scopes};
use crate::syntax::literal_string;

/// `strcpy(dst, src)` and `strcat(dst, src)` copy until the end of the source, however
/// large the destination is; a longer source overwrites the memory after it. Functions
/// that take the size, as `snprintf` or `strlcpy`, or a length checked before the copy,
/// avoid that.
///
/// A string literal copied with `strcpy` is reported only where it goes into an array the
/// file declares too small for it, and a copy is left alone where a condition before it
/// measures the source or the destination with `strlen`.
pub(crate) struct UnboundedStringCopy(RuleInfo);

impl UnboundedStringCopy {
    pub(crate) fn new() -> Self {
        Self(info(
            "unbounded-string-copy",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-120"],
            "a string is copied or appended with a function that does not know the size of the destination",
        ))
    }
}

impl Default for UnboundedStringCopy {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnboundedStringCopy {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let names: [&[u8]; 5] = [b"strcpy", b"strcat", b"stpcpy", b"wcscpy", b"wcscat"];
        for call in Calls::named(cx, &names) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let [destination, source] = args.as_slice() else { continue };
            let appends = call.name() == b"strcat" || call.name() == b"wcscat";
            if literal_string(*source).is_some() && !appends {
                // A literal has a known length: only an array the file declares too small
                // for it is a finding.
                if too_small(&scopes, *destination, *source) {
                    report(cx, call.callee, call.name());
                }
                continue;
            }
            if measured(cx, call.node, *destination, *source) {
                continue;
            }
            if !as_written(&scopes, call.node) {
                continue;
            }
            report(cx, call.callee, call.name());
        }
    }
}

fn report(cx: &mut Context<'_>, callee: SyntaxNode<'_>, name: &[u8]) {
    let name = String::from_utf8_lossy(name).into_owned();
    cx.report(callee, format!("`{name}` does not know how large its destination is"))
        .note("a source longer than the destination overwrites the memory after it; pass the size, as `snprintf` does")
        .emit();
}

/// Whether a string literal is copied into an array the file declares without room for it.
fn too_small(scopes: &Scopes<'_>, destination: SyntaxNode<'_>, source: SyntaxNode<'_>) -> bool {
    let Some(text) = literal_string(source) else { return false };
    let Some(decl) = scopes.decl_of(destination) else { return false };
    if decl.kind == DeclKind::Parameter || !char_array(&decl) {
        return false;
    }
    array_length(&decl).is_some_and(|length| u64::try_from(text.len()).is_ok_and(|n| n >= length))
}

/// Whether the lengths were measured before the copy: a condition earlier in the function
/// takes the `strlen` of a name of the source or the destination, as in
/// `if (strlen(arg) >= MAX)`, or the destination is computed from a length.
fn measured(
    cx: &Context<'_>,
    call: SyntaxNode<'_>,
    destination: SyntaxNode<'_>,
    source: SyntaxNode<'_>,
) -> bool {
    if cx.text_of(destination).contains("strlen") {
        return true;
    }
    let names: Vec<&[u8]> = [source, destination]
        .into_iter()
        .flat_map(|n| std::iter::once(n).chain(n.descendants()))
        .filter(|n| n.kind() == NAME_REF)
        .map(SyntaxNode::text)
        .collect();
    let Some(function) = call.ancestors().find(|a| a.kind() == FUNCTION_DEF) else { return false };
    let start = call.text_range().start;
    function.descendants().filter(|n| n.kind() == CALL_EXPR && n.text_range().end <= start).any(|n| {
        crate::syntax::Call::of(n).is_some_and(|c| c.name() == b"strlen" || c.name() == b"wcslen")
            && n.ancestors().any(|a| a.kind() == IF_STMT || a.kind() == WHILE_STMT || a.kind() == FOR_STMT)
            && n.descendants().filter(|d| d.kind() == NAME_REF).any(|d| names.contains(&d.text()))
    })
}
