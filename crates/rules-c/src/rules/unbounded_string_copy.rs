use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::{Calls, array_length, char_array};
use crate::scope::{DeclKind, Scopes};
use crate::syntax::literal_string;

/// `strcpy(dst, src)` and `strcat(dst, src)` copy until the end of the source, however
/// large the destination is; a longer source overwrites the memory after it. Functions
/// that take the size, as `snprintf` or `strlcpy`, or a length checked before the copy,
/// avoid that.
///
/// A copy of a string literal into an array the file declares with room for it is left
/// alone.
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
            if fits(&scopes, *destination, *source) && call.name() != b"strcat" && call.name() != b"wcscat" {
                continue;
            }
            if !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(call.callee, format!("`{name}` does not know how large its destination is"))
                .note("a source longer than the destination overwrites the memory after it; pass the size, as `snprintf` does")
                .emit();
        }
    }
}

/// Whether the source is a string literal that fits an array the file declares.
fn fits(
    scopes: &Scopes<'_>,
    destination: tx0_syntax::SyntaxNode<'_>,
    source: tx0_syntax::SyntaxNode<'_>,
) -> bool {
    let Some(text) = literal_string(source) else { return false };
    let Some(decl) = scopes.decl_of(destination) else { return false };
    decl.kind != DeclKind::Parameter
        && char_array(&decl)
        && array_length(&decl).is_some_and(|l| u64::try_from(text.len()).is_ok_and(|n| n < l))
}
