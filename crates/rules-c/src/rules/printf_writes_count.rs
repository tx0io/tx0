use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::literal_string;

/// `printf("%s%n", name, &len)`: `%n` stores the number of characters written so far
/// through a pointer argument. It is rarely needed, since the functions return the count,
/// and it is the conversion that turns a format string attack into a write to memory; some
/// libraries refuse it.
pub(crate) struct PrintfWritesCount(RuleInfo);

impl PrintfWritesCount {
    pub(crate) fn new() -> Self {
        Self(info(
            "printf-writes-count",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-134"],
            "a format of `printf` has the `%n` conversion, which writes to memory",
        ))
    }
}

impl Default for PrintfWritesCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PrintfWritesCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let functions: [(&[u8], usize); 5] =
            [(b"printf", 0), (b"fprintf", 1), (b"sprintf", 1), (b"snprintf", 2), (b"dprintf", 1)];
        let names: Vec<&[u8]> = functions.iter().map(|f| f.0).collect();
        for call in Calls::named(cx, &names) {
            let Some(&(_, index)) = functions.iter().find(|f| f.0 == call.name()) else { continue };
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(format) = call.arguments().and_then(|a| a.get(index).copied()) else { continue };
            let Some(text) = literal_string(format) else { continue };
            if !writes_count(&text) || !as_written(&scopes, call.node) {
                continue;
            }
            cx.report(format, "the format has `%n`, which writes the count of characters to memory")
                .note("use the return value of the call for the count")
                .emit();
        }
    }
}

/// Whether a format has a `%n` conversion.
fn writes_count(format: &[u8]) -> bool {
    let mut i = 0;
    while i < format.len() {
        if format[i] != b'%' {
            i += 1;
            continue;
        }
        i += 1;
        if format.get(i) == Some(&b'%') {
            i += 1;
            continue;
        }
        while format.get(i).is_some_and(|c| b"-+ #0123456789.*hlLjzt".contains(c)) {
            i += 1;
        }
        if format.get(i) == Some(&b'n') {
            return true;
        }
        i += 1;
    }
    false
}
