use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ARG_LIST, CLASS_DEF, KEYWORD_ARG};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::metrics::{name_of, name_span};
use crate::scope::Scopes;

/// `class ConfigError(BaseException):`: `BaseException` is the root of the hierarchy and
/// is meant for exceptions that end a program, such as `SystemExit` and
/// `KeyboardInterrupt`. Handlers written as `except Exception:` do not catch a class
/// derived from it directly, so it passes through code meant to handle all errors.
/// Ordinary errors derive from `Exception`.
pub(crate) struct ClassSkipsExceptionBase(RuleInfo);

impl ClassSkipsExceptionBase {
    pub(crate) fn new() -> Self {
        Self(info(
            "class-skips-exception-base",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a class derives from `BaseException` directly, so `except Exception` misses it",
        ))
    }
}

impl Default for ClassSkipsExceptionBase {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClassSkipsExceptionBase {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for class in cx.nodes_of(CLASS_DEF) {
            let Some(bases) = class.child(ARG_LIST) else { continue };
            let Some(base) =
                bases.children().find(|b| b.kind() != KEYWORD_ARG && b.text() == b"BaseException")
            else {
                continue;
            };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if scopes.builtin(base) != Some("BaseException") {
                continue;
            }
            let name = name_of(class);
            cx.report_span(
                name_span(class),
                crate::symbol(class),
                format!("`{name}` derives from `BaseException`, so `except Exception` does not catch it"),
            )
            .note("derive ordinary errors from `Exception`")
            .emit();
        }
    }
}
