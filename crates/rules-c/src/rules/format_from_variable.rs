use tx0_c::kind::{FIELD_EXPR, INDEX_EXPR, NAME_REF};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::{one_line, unparen};

/// `printf(msg)`: if the text contains `%`, `printf` reads arguments that were never
/// passed, and `%n` writes to memory; when the text comes from input, that is a way in.
/// `printf("%s", msg)` or `fputs` print it as it is.
///
/// The format must be a variable, field or element, with no arguments after it; a call
/// such as a translation function is left alone.
pub(crate) struct FormatFromVariable(RuleInfo);

impl FormatFromVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "format-from-variable",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-134"],
            "a variable is used as the format of `printf` without other arguments",
        ))
    }
}

impl Default for FormatFromVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FormatFromVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let functions: [(&[u8], usize); 6] = [
            (b"printf", 0),
            (b"fprintf", 1),
            (b"sprintf", 1),
            (b"snprintf", 2),
            (b"dprintf", 1),
            (b"syslog", 1),
        ];
        let names: Vec<&[u8]> = functions.iter().map(|f| f.0).collect();
        for call in Calls::named(cx, &names) {
            let Some(&(_, index)) = functions.iter().find(|f| f.0 == call.name()) else { continue };
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            if args.len() != index + 1 {
                continue;
            }
            let format = unparen(args[index]);
            if ![NAME_REF, FIELD_EXPR, INDEX_EXPR].contains(&format.kind()) || !as_written(&scopes, call.node)
            {
                continue;
            }
            if format.kind() == NAME_REF && scopes.decl_of(format).is_none() {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            let text = one_line(cx, format);
            cx.report(format, format!("`{text}` is used as the format of `{name}`"))
                .note(
                    "a `%` in the text reads arguments that were not passed; print it with a `\"%s\"` format",
                )
                .emit();
        }
    }
}
