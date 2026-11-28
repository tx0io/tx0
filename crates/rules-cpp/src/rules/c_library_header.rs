use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{HEADER_NAME, INCLUDE_DIRECTIVE};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule};

use super::info;

/// The C++ forms of the C headers, `<cstdio>`, `<cstring>` and the others, declare the
/// functions in namespace `std` and are the forms the C++ standard describes; the `.h` forms
/// are kept for compatibility. Headers ending in `.h`, which C may read too, are left alone.
/// The fix rewrites the include.
pub(crate) struct CLibraryHeader(RuleInfo);

impl CLibraryHeader {
    pub(crate) fn new() -> Self {
        Self(info(
            "c-library-header",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a C library header is included by its C name, as `<stdio.h>`, instead of the C++ form `<cstdio>`",
        ))
    }
}

impl Default for CLibraryHeader {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CLibraryHeader {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const HEADERS: [&str; 21] = [
            "assert", "ctype", "errno", "fenv", "float", "inttypes", "limits", "locale", "math", "setjmp",
            "signal", "stdarg", "stddef", "stdint", "stdio", "stdlib", "string", "time", "uchar", "wchar",
            "wctype",
        ];
        if crate::cxx::shared_with_c(cx) {
            return;
        }
        for include in cx.nodes_of(INCLUDE_DIRECTIVE) {
            let Some(header) = include.child_token(HEADER_NAME) else { continue };
            let Ok(written) = std::str::from_utf8(header.text()) else { continue };
            let Some(stem) = written.strip_prefix('<').and_then(|w| w.strip_suffix(".h>")) else { continue };
            if !HEADERS.contains(&stem) {
                continue;
            }
            let range = header.text_range();
            cx.report(include, format!("`{written}` is the C name of `<c{stem}>`"))
                .fix(
                    Applicability::Safe,
                    format!("include `<c{stem}>`"),
                    vec![Edit { span: Span::new(range.start, range.end), replacement: format!("<c{stem}>") }],
                )
                .emit();
        }
    }
}
