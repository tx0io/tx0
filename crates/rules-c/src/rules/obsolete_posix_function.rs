use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;

/// `bzero(buf, n)`, `index(s, c)`, `usleep(100)`, `inet_addr(text)`: functions that POSIX
/// marked obsolete and removed, or never took from the systems they came from. They may be
/// missing on other systems, and some have flaws their replacements fix: `inet_addr`
/// cannot tell the address 255.255.255.255 from an error, and `getpass` reads into a
/// static buffer of unspecified length.
///
/// Only calls of the C library's functions count: the file must include one of its
/// headers, and a file that declares its own function of the name is left alone.
pub(crate) struct ObsoletePosixFunction(RuleInfo);

impl ObsoletePosixFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "obsolete-posix-function",
            Tier::Recommended,
            Level::Warning,
            &["maintainability", "cwe-477"],
            "a function is called that POSIX removed or marks as obsolete",
        ))
    }
}

impl Default for ObsoletePosixFunction {
    fn default() -> Self {
        Self::new()
    }
}

/// The functions with what replaces them.
const OBSOLETE: &[(&[u8], &str)] = &[
    (b"bcopy", "`memmove`"),
    (b"bzero", "`memset`"),
    (b"bcmp", "`memcmp`"),
    (b"index", "`strchr`"),
    (b"rindex", "`strrchr`"),
    (b"getpass", "reading the terminal with echo turned off by `tcsetattr`"),
    (b"valloc", "`posix_memalign`"),
    (b"ualarm", "`setitimer` or `timer_settime`"),
    (b"usleep", "`nanosleep`"),
    (b"inet_addr", "`inet_pton`"),
    (b"ecvt", "`snprintf`"),
    (b"fcvt", "`snprintf`"),
    (b"gcvt", "`snprintf`"),
    (b"ftime", "`clock_gettime`"),
    (b"cuserid", "`getpwuid(geteuid())`"),
    (b"getdtablesize", "`sysconf(_SC_OPEN_MAX)`"),
];

impl Rule for ObsoletePosixFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        // Without a header of the C library, these names belong to the project, as in
        // the Linux kernel.
        let headers: [&[u8]; 7] =
            [b"strings.h", b"string.h", b"unistd.h", b"stdlib.h", b"stdio.h", b"arpa/inet.h", b"sys/timeb.h"];
        if !headers.iter().any(|h| super::parts::includes(cx, h)) {
            return;
        }
        let names: Vec<&[u8]> = OBSOLETE.iter().map(|(n, _)| *n).collect();
        for call in Calls::named(cx, &names) {
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            let Some((name, replacement)) = OBSOLETE.iter().find(|(n, _)| *n == call.name()) else {
                continue;
            };
            let name = String::from_utf8_lossy(name);
            cx.report(call.callee, format!("`{name}` is obsolete in POSIX"))
                .note(format!("use {replacement}"))
                .emit();
        }
    }
}
