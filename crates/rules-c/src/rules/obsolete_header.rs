use tx0_c::kind::{HEADER_NAME, INCLUDE_DIRECTIVE};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `#include <varargs.h>` or `<malloc.h>`: these headers predate the standard or belong to
/// one system; compilers have removed some of them, and others declare only what a
/// standard header declares too.
pub(crate) struct ObsoleteHeader(RuleInfo);

impl ObsoleteHeader {
    pub(crate) fn new() -> Self {
        Self(info(
            "obsolete-header",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a header is included that is obsolete or specific to one system, with a standard replacement",
        ))
    }
}

impl Default for ObsoleteHeader {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ObsoleteHeader {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(INCLUDE_DIRECTIVE).collect();
        for directive in found {
            let Some(name) = directive.child_token(HEADER_NAME) else { continue };
            let text = name.text();
            let inner = &text[1..text.len().saturating_sub(1)];
            let Some((_, instead)) = HEADERS.iter().find(|(h, _)| h.as_bytes() == inner) else { continue };
            let shown = String::from_utf8_lossy(inner).into_owned();
            cx.report(directive, format!("<{shown}> is obsolete; {instead}")).emit();
        }
    }
}

const HEADERS: &[(&str, &str)] = &[
    ("varargs.h", "use <stdarg.h>"),
    ("malloc.h", "<stdlib.h> declares the allocation functions"),
    ("memory.h", "<string.h> declares the memory functions"),
    ("values.h", "use <limits.h> and <float.h>"),
    ("sys/timeb.h", "use <time.h> and `clock_gettime`"),
    ("termio.h", "use <termios.h>"),
    ("sgtty.h", "use <termios.h>"),
    ("regexp.h", "use <regex.h>"),
];
