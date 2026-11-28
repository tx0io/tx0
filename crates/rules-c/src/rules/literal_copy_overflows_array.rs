use tx0_c::kind::PREFIX_EXPR;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{as_written, info, library_function};
use crate::facts::{Calls, array_length, char_array};
use crate::scope::{DeclKind, Scopes};
use crate::syntax::{literal_string, unparen};

/// `char code[4]; strcpy(code, "ABCD");`: the literal needs one byte more than its
/// characters for the terminating null, so copying it writes past the end of the array.
///
/// The array must be a variable declared in the file with a character type and a literal
/// length; `sprintf` counts only with a format without `%`.
pub(crate) struct LiteralCopyOverflowsArray(RuleInfo);

impl LiteralCopyOverflowsArray {
    pub(crate) fn new() -> Self {
        Self(info(
            "literal-copy-overflows-array",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-787"],
            "a string literal longer than an array is copied into it with `strcpy` or `sprintf`",
        ))
    }
}

impl Default for LiteralCopyOverflowsArray {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LiteralCopyOverflowsArray {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"strcpy", b"sprintf"]) {
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            if args.len() != 2 {
                continue;
            }
            let dst = unparen(args[0]);
            if dst.kind() == PREFIX_EXPR {
                continue;
            }
            let Some(decl) = scopes.decl_of(dst).filter(|d| d.is_object() && d.kind != DeclKind::Parameter)
            else {
                continue;
            };
            let (Some(length), true) = (array_length(&decl), char_array(&decl)) else { continue };
            let Some(text) = literal_string(args[1]) else { continue };
            if text.contains(&b'\\') || (call.name() == b"sprintf" && text.contains(&b'%')) {
                continue;
            }
            let needed = text.len() as u64 + 1;
            if needed <= length {
                continue;
            }
            let (name, function) =
                (crate::facts::name_of(decl.name), String::from_utf8_lossy(call.name()).into_owned());
            cx.report(
                call.node,
                format!("`{function}` writes {needed} bytes into `{name}`, which holds {length}"),
            )
            .emit();
        }
    }
}
