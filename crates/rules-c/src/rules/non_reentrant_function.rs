use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;

/// `strtok`, `localtime`, `gmtime`, `ctime`, `asctime`, `getpwnam`, `gethostbyname` and
/// the like keep their result or their state in one static buffer, which the next call
/// from anywhere overwrites; in threads, or with two uses at once, results are mixed up.
/// The `_r` variants take a buffer of the caller's.
pub(crate) struct NonReentrantFunction(RuleInfo);

impl NonReentrantFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "non-reentrant-function",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a library function that returns a pointer to shared static storage is called",
        ))
    }
}

impl Default for NonReentrantFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NonReentrantFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let names: [&[u8]; 14] = [
            b"strtok",
            b"localtime",
            b"gmtime",
            b"ctime",
            b"asctime",
            b"getpwnam",
            b"getpwuid",
            b"getgrnam",
            b"getgrgid",
            b"gethostbyname",
            b"gethostbyaddr",
            b"getlogin",
            b"ttyname",
            b"inet_ntoa",
        ];
        for call in Calls::named(cx, &names) {
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(
                call.callee,
                format!("`{name}` keeps its result in static storage that the next call overwrites"),
            )
            .note("use the reentrant variant that takes a buffer, such as the one ending in `_r`")
            .emit();
        }
    }
}
