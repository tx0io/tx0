use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::literal_string;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// `mkstemp("/tmp/dataXXXXXX")` or `strtok("a,b,c", ",")`: these functions write into the
/// string they are given, and a string literal may not be modified; it usually lives in
/// read-only memory, so the program crashes, or literals that share storage change.
pub(crate) struct LiteralGivenToWritingFunction(RuleInfo);

impl LiteralGivenToWritingFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "literal-given-to-writing-function",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-758"],
            "a string literal is passed where a function writes, as to `strtok`, `mkstemp` or the destination of `strcpy`",
        ))
    }
}

impl Default for LiteralGivenToWritingFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LiteralGivenToWritingFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, WRITERS) {
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let Some(first) = args.first() else { continue };
            if literal_string(*first).is_none() {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(*first, format!("`{name}` writes into this string literal, which may not be modified"))
                .emit();
        }
    }
}

/// Library functions that write into the string given as their first argument.
const WRITERS: &[&[u8]] = &[
    b"strtok",
    b"strcpy",
    b"strncpy",
    b"strcat",
    b"strncat",
    b"sprintf",
    b"snprintf",
    b"vsprintf",
    b"vsnprintf",
    b"mkstemp",
    b"mkstemps",
    b"mkdtemp",
    b"mktemp",
    b"gets",
    b"fgets",
    b"memset",
    b"memcpy",
    b"memmove",
    b"strsep",
];
