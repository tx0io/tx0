use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::{may_vary, one_line, same_tokens};

/// `memcpy(buf, buf, n)` or `strcpy(s, s)`: these functions require that source and
/// destination do not overlap, and a copy of a buffer onto itself either does nothing or
/// is undefined. Often one of the two arguments was meant to be another buffer.
pub(crate) struct CopyOntoItself(RuleInfo);

impl CopyOntoItself {
    pub(crate) fn new() -> Self {
        Self(info(
            "copy-onto-itself",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a buffer is copied onto itself with a function that requires them apart",
        ))
    }
}

impl Default for CopyOntoItself {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CopyOntoItself {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let names: [&[u8]; 5] = [b"memcpy", b"strcpy", b"strncpy", b"strcat", b"strncat"];
        for call in Calls::named(cx, &names) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let [destination, source, ..] = args.as_slice() else { continue };
            if !same_tokens(*destination, *source)
                || may_vary(*destination)
                || !as_written(&scopes, call.node)
            {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            let buffer = one_line(cx, *destination);
            cx.report(call.node, format!("`{name}` copies `{buffer}` onto itself"))
                .note("source and destination must not overlap; one of them is probably the wrong buffer")
                .emit();
        }
    }
}
