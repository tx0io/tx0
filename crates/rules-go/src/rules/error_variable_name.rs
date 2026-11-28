use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{IDENT, VAR_SPEC};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{called, unparen};

/// `var NotFound = errors.New("not found")`: errors that a package declares for callers to
/// compare with are named `ErrNotFound`, or `errNotFound` when unexported, so that their
/// role is clear wherever they are used, as with `io.EOF`'s neighbours `io.ErrClosedPipe`
/// and `os.ErrNotExist`.
///
/// Reported are variables declared at the top level with the value of `errors.New` or
/// `fmt.Errorf` whose name does not start with `Err` or `err`.
pub(crate) struct ErrorVariableName(RuleInfo);

impl ErrorVariableName {
    pub(crate) fn new() -> Self {
        Self(info(
            "error-variable-name",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a package-level error variable is not named with the prefix `Err` or `err`",
        ))
    }
}

impl Default for ErrorVariableName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErrorVariableName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"errors") && !scope::imports(tree, b"fmt") {
            return;
        }
        let scopes = Scopes::of(cx);
        for spec in cx.nodes_of(VAR_SPEC) {
            let top = spec
                .parent()
                .and_then(tx0_syntax::SyntaxNode::parent)
                .is_some_and(|p| p.kind() == tx0_go::kind::SOURCE_FILE);
            if !top {
                continue;
            }
            let names: Vec<_> = spec.child_tokens().filter(|t| t.kind() == IDENT).collect();
            let Some(values) = spec.children().find(|c| c.kind() == tx0_go::kind::EXPR_LIST) else {
                continue;
            };
            let values: Vec<_> = values.children().collect();
            if names.len() != values.len() {
                continue;
            }
            for (name, value) in names.iter().zip(values) {
                let made = matches!(
                    called(&scopes, unparen(value)),
                    Some((b"errors", b"New") | (b"fmt", b"Errorf"))
                );
                let text = name.text();
                if !made || text.starts_with(b"Err") || text.starts_with(b"err") || text == b"_" {
                    continue;
                }
                let range = name.text_range();
                cx.report_span(
                    tx0_diagnostics::Span::new(range.start, range.end),
                    crate::symbol(spec),
                    format!(
                        "the error `{}` is not named `Err...` or `err...`",
                        String::from_utf8_lossy(text)
                    ),
                )
                .emit();
            }
        }
    }
}
