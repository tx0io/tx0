use tx0_c::kind::EXPR_STMT;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;

/// `toupper(c);` or `strlen(name);` as a statement: these functions change nothing and
/// only return a value, so throwing the value away makes the call useless. Usually the
/// result was meant to be assigned, as in `c = toupper(c);`.
///
/// Only the C library's functions count, called as a statement of their own; a cast to
/// `void` says the call is meant and is left alone.
pub(crate) struct ResultOnlyCallDiscarded(RuleInfo);

impl ResultOnlyCallDiscarded {
    pub(crate) fn new() -> Self {
        Self(info(
            "result-only-call-discarded",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a library function whose only effect is its result is called as a statement, so the call does nothing",
        ))
    }
}

impl Default for ResultOnlyCallDiscarded {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ResultOnlyCallDiscarded {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, NAMES) {
            if call.node.parent().is_none_or(|p| p.kind() != EXPR_STMT) {
                continue;
            }
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(
                call.node,
                format!("the result of `{name}` is thrown away, and the call does nothing else"),
            )
            .emit();
        }
    }
}

/// Functions of the C library that have no effect but their result.
const NAMES: &[&[u8]] = &[
    b"strlen",
    b"strnlen",
    b"strcmp",
    b"strncmp",
    b"strcasecmp",
    b"strncasecmp",
    b"memcmp",
    b"strchr",
    b"strrchr",
    b"strstr",
    b"memchr",
    b"strspn",
    b"strcspn",
    b"strpbrk",
    b"toupper",
    b"tolower",
    b"isalpha",
    b"isdigit",
    b"isalnum",
    b"isspace",
    b"isupper",
    b"islower",
    b"isxdigit",
    b"ispunct",
    b"isprint",
    b"iscntrl",
    b"isgraph",
    b"abs",
    b"labs",
    b"llabs",
    b"fabs",
    b"sqrt",
    b"floor",
    b"ceil",
    b"round",
    b"pow",
    b"atoi",
    b"atol",
    b"atoll",
    b"atof",
];
