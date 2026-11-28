use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, EXPORT_DECL, IMPORT_DECL, STRING};

use super::info;
use crate::syntax::string_constant;

/// An import of `/Users/me/project/src/util` or `C:\work\src\util` only resolves on the
/// machine where it was written; it usually comes from an editor's automatic import. A
/// relative path or a package name works everywhere.
///
/// Reported are import, export and `require` sources that start with `/home/`, `/Users/`,
/// `/root/`, a drive letter or `file:`.
pub(crate) struct AbsoluteImportPath(RuleInfo);

impl AbsoluteImportPath {
    pub(crate) fn new() -> Self {
        Self(info(
            "absolute-import-path",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a module is imported by an absolute path of one machine, such as `/home/...` or `C:\\...`",
        ))
    }
}

impl Default for AbsoluteImportPath {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AbsoluteImportPath {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !(text.contains("/home/")
            || text.contains("/Users/")
            || text.contains("/root/")
            || text.contains(":\\")
            || text.contains(":/")
            || text.contains("file:"))
        {
            return;
        }
        let machine = |source: &str| {
            let b = source.as_bytes();
            source.starts_with("/home/")
                || source.starts_with("/Users/")
                || source.starts_with("/root/")
                || source.starts_with("file:")
                || (b.len() > 2
                    && b[0].is_ascii_alphabetic()
                    && b[1] == b':'
                    && (b[2] == b'/' || b[2] == b'\\'))
        };
        for decl in cx.nodes_of(IMPORT_DECL).chain(cx.nodes_of(EXPORT_DECL)) {
            let Some(source) = decl.child_tokens().find(|t| t.kind() == STRING) else { continue };
            let value = crate::syntax::string_value(source.text()).unwrap_or_default();
            if machine(&value) {
                cx.report_span(
                    crate::syntax::token_span(source),
                    crate::symbol(decl),
                    format!("`{value}` is a path on one machine"),
                )
                .emit();
            }
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if crate::syntax::callee(call).is_some_and(|c| c.text() == b"require")
                && let Some(value) = crate::syntax::arguments(call)
                    .first()
                    .and_then(|a| string_constant(*a))
                    .filter(|v| machine(v))
            {
                cx.report(call, format!("`{value}` is a path on one machine")).emit();
            }
        }
    }
}
