use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, EXPR_STMT};
use tx0_rule::{Context, Rule, Triggers};

use crate::api::method_call;

use super::info;

/// `mock.called_once_with(1)` is not an assertion: on a `Mock` any unknown attribute is a new
/// mock, so the call returns another mock and the test passes whatever happened. The
/// methods that check are named `assert_called_once_with`, `assert_called_with`,
/// `assert_not_called` and so on. Reported are calls of these names without the prefix,
/// whose result is dropped, and calls of names that start like an assertion
/// (`assert_called…`, `assert_awaited…`) but
/// are none of the real ones, which only Python 3.12 and later turn into errors.
pub(crate) struct MockCheckWithoutAssert(RuleInfo);

impl MockCheckWithoutAssert {
    pub(crate) fn new() -> Self {
        Self(info(
            "mock-check-without-assert",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a mock check such as `called_once_with` is written without `assert_`, so it checks nothing",
        ))
    }
}

impl Default for MockCheckWithoutAssert {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MockCheckWithoutAssert {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            if call.parent().is_none_or(|p| p.kind() != EXPR_STMT) {
                continue;
            }
            let Some((_, name)) = method_call(call) else { continue };
            let text = String::from_utf8_lossy(name).into_owned();
            let message = if REAL.iter().any(|r| r.strip_prefix("assert_") == Some(text.as_str())) {
                format!("`{text}` only makes another mock; the check is `assert_{text}`")
            } else if PREFIXES.iter().any(|p| text.starts_with(p)) && !REAL.contains(&text.as_str()) {
                format!("`{text}` is not a mock assertion and checks nothing on older Python versions")
            } else {
                continue;
            };
            cx.report(call, message).emit();
        }
    }
}

/// The assertion methods of `unittest.mock`.
const REAL: [&str; 12] = [
    "assert_called",
    "assert_called_once",
    "assert_called_with",
    "assert_called_once_with",
    "assert_any_call",
    "assert_has_calls",
    "assert_not_called",
    "assert_awaited",
    "assert_awaited_once",
    "assert_awaited_with",
    "assert_awaited_once_with",
    "assert_not_awaited",
];

/// The starts of the names of mock assertions.
const PREFIXES: [&str; 2] = ["assert_called", "assert_awaited"];
