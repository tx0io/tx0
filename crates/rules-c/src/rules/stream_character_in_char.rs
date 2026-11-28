use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::parts::stored_width;
use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;

/// `char c = getchar();`: `getchar`, `getc` and `fgetc` return an `int` so that `EOF` is
/// a value apart from every character. Stored in a `char`, `EOF` becomes a character, the
/// byte 255 either ends the input early or `EOF` is never seen, depending on whether
/// `char` is signed.
///
/// The result must be stored, without a cast, in a variable declared as a `char` of any
/// signedness in the file.
pub(crate) struct StreamCharacterInChar(RuleInfo);

impl StreamCharacterInChar {
    pub(crate) fn new() -> Self {
        Self(info(
            "stream-character-in-char",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-197"],
            "the result of `getchar`, `getc` or `fgetc` is stored in a `char`, where `EOF` cannot be told apart",
        ))
    }
}

impl Default for StreamCharacterInChar {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StreamCharacterInChar {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["getchar", "getc", "fgetc"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"getchar", b"getc", b"fgetc"]) {
            if !library_function(&scopes, call.name()) || scopes.mentions(b"EOF") {
                continue;
            }
            let Some((width, name)) = stored_width(&scopes, call.node) else { continue };
            if width.bits != 8 || !as_written(&scopes, call.node) {
                continue;
            }
            let function = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(call.node, format!("`{function}` returns an `int`, and `{name}` as a `char` cannot keep `EOF` apart from a character"))
                .note("store the result in an `int` and compare it with `EOF` before converting it")
                .emit();
        }
    }
}
