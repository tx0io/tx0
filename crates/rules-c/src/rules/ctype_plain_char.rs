use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::one_line;
use crate::types::{Base, type_of};

/// `isspace(*p)` with `char *p`: the functions of `ctype.h` take an `int` that must be an
/// `unsigned char` value or `EOF`. Where `char` is signed, bytes above 127 are negative and
/// index outside the library's tables; `isspace((unsigned char)*p)` is defined.
///
/// The argument must have the type plain `char` as the file declares it.
pub(crate) struct CtypePlainChar(RuleInfo);

impl CtypePlainChar {
    pub(crate) fn new() -> Self {
        Self(info(
            "ctype-plain-char",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a plain `char` is passed to a function of `ctype.h`, which is undefined for negative values",
        ))
    }
}

impl Default for CtypePlainChar {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CtypePlainChar {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let names: [&[u8]; 15] = [
            b"isalnum",
            b"isalpha",
            b"isblank",
            b"iscntrl",
            b"isdigit",
            b"isgraph",
            b"islower",
            b"isprint",
            b"ispunct",
            b"isspace",
            b"isupper",
            b"isxdigit",
            b"tolower",
            b"toupper",
            b"isascii",
        ];
        for call in Calls::named(cx, &names) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let [arg] = args.as_slice() else { continue };
            let plain = type_of(&scopes, *arg).is_some_and(|t| t.derived.is_empty() && t.base == Base::Char);
            if !plain || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            let value = one_line(cx, *arg);
            cx.report(*arg, format!("`{value}` is a `char`, which may be negative when given to `{name}`"))
                .note("convert it first, as `(unsigned char)c`")
                .emit();
        }
    }
}
