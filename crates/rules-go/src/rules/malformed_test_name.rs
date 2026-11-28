use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{FUNC_DECL, IDENT, PARAM_DECL, PARAM_LIST, RECEIVER};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// `func Testparse(t *testing.T)`: `go test` runs a function as a test only when the
/// word after `Test` does not start with a lower-case letter, so this one is never run
/// and its failures are never seen. The same holds for `Benchmark` and `Fuzz`.
///
/// Reported are functions of files ending in `_test.go` whose name starts with `Test`,
/// `Benchmark` or `Fuzz` followed by a lower-case letter and that take a single parameter
/// written `*testing.T`, `*testing.B` or `*testing.F`, which shows that a test was meant.
pub(crate) struct MalformedTestName(RuleInfo);

impl MalformedTestName {
    pub(crate) fn new() -> Self {
        Self(info(
            "malformed-test-name",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a test function is named so that `go test` never runs it",
        ))
    }
}

impl Default for MalformedTestName {
    fn default() -> Self {
        Self::new()
    }
}

const KINDS: [(&str, &[u8]); 3] =
    [("Test", b"*testing.T"), ("Benchmark", b"*testing.B"), ("Fuzz", b"*testing.F")];

impl Rule for MalformedTestName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNC_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.path().ends_with("_test.go") {
            return;
        }
        for function in cx.nodes_of(FUNC_DECL) {
            if function.child(RECEIVER).is_some() {
                continue;
            }
            let Some(name) = function.child_token(IDENT) else { continue };
            let text = String::from_utf8_lossy(name.text()).into_owned();
            let Some((prefix, param)) = KINDS.iter().find(|(p, _)| text.starts_with(p)) else { continue };
            let starts_lower = text[prefix.len()..].chars().next().is_some_and(char::is_lowercase);
            let params: Vec<_> = function
                .child(PARAM_LIST)
                .map(|l| l.children().filter(|n| n.kind() == PARAM_DECL).collect())
                .unwrap_or_default();
            let [only] = params.as_slice() else { continue };
            let ty = only.children().last().map(|t| cx.text_of(t).replace(' ', ""));
            if !starts_lower || ty.as_deref().map(str::as_bytes) != Some(*param) {
                continue;
            }
            let span = name.text_range();
            let rest = &text[prefix.len()..];
            let mut fixed: String = rest.chars().take(1).flat_map(char::to_uppercase).collect();
            fixed.extend(rest.chars().skip(1));
            cx.report_span(
                tx0_diagnostics::Span::new(span.start, span.end),
                crate::symbol(function),
                format!(
                    "`go test` does not run `{text}`, because `{prefix}` is followed by a lower-case letter"
                ),
            )
            .note(format!("name it `{prefix}{fixed}` or `{prefix}_{rest}`"))
            .emit();
        }
    }
}
