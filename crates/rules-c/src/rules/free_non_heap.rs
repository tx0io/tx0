use tx0_c::kind::{AMP, ARROW, FIELD_EXPR, INDEX_EXPR, LITERAL, NAME_REF, PREFIX_EXPR, STRING_CONCAT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{Call, unparen};
use crate::types::{Derived, derivations};

/// `free(&x)`, `free(buf)` for an array `buf`, `free("text")`: memory that `malloc` did not
/// return cannot be freed, and passing it to `free` corrupts the heap or crashes.
///
/// Counted are the address of a variable, of one of its fields or of an element of an
/// array, an array declared in the file with its brackets in its own declarator and not as
/// a parameter, which would be a pointer, and string literals. The function must be the C
/// library's `free`.
pub(crate) struct FreeNonHeap(RuleInfo);

impl FreeNonHeap {
    pub(crate) fn new() -> Self {
        Self(info(
            "free-non-heap",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`free` is given memory that was not allocated on the heap",
        ))
    }
}

impl Default for FreeNonHeap {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FreeNonHeap {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).text(&["free"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("free") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(tx0_c::kind::CALL_EXPR).filter_map(Call::of) {
            if call.name() != b"free" || !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let [arg] = args.as_slice() else { continue };
            let arg = unparen(*arg);
            let what = if arg.kind() == LITERAL || arg.kind() == STRING_CONCAT {
                arg.first_token()
                    .filter(|t| t.kind() == tx0_c::kind::STRING_LITERAL)
                    .map(|_| ("a string literal".to_owned(), None))
            } else if arg.kind() == PREFIX_EXPR && arg.child_token(AMP).is_some() {
                arg.first_child().and_then(|o| variable(&scopes, o)).map(|d| {
                    (format!("the address of `{}`", String::from_utf8_lossy(d.name.text())), Some(d))
                })
            } else {
                scopes
                    .decl_of(arg)
                    .filter(|d| array(d) && d.kind != DeclKind::Parameter)
                    .map(|d| (format!("the array `{}`", String::from_utf8_lossy(d.name.text())), Some(d)))
            };
            let Some((what, decl)) = what else { continue };
            if !decl.is_none_or(|d| d.certain()) || !as_written(&scopes, call.node) {
                continue;
            }
            let mut report = cx
                .report(call.node, format!("`free` is given {what}, which was not allocated with `malloc`"))
                .note("freeing memory that is not on the heap corrupts the heap or crashes");
            if let Some(decl) = decl {
                report = report.label(decl.node, "declared here");
            }
            report.emit();
        }
    }
}

/// The variable an object belongs to: a variable, one of its fields, or an element of an
/// array that is not a parameter.
fn variable<'a>(scopes: &Scopes<'a>, object: SyntaxNode<'a>) -> Option<Decl<'a>> {
    let object = unparen(object);
    let kind = object.kind();
    if kind == NAME_REF {
        return scopes.decl_of(object).filter(Decl::is_object);
    }
    if kind == FIELD_EXPR && object.child_token(ARROW).is_none() {
        return variable(scopes, object.first_child()?);
    }
    if kind == INDEX_EXPR {
        let base = object.first_child()?;
        return scopes.decl_of(base).filter(|d| array(d) && d.kind != DeclKind::Parameter && d.is_object());
    }
    None
}

fn array(decl: &Decl<'_>) -> bool {
    decl.declarator.and_then(derivations).is_some_and(|d| d.first() == Some(&Derived::Array))
}
