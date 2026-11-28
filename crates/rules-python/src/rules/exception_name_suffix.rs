use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{ARG_LIST, CLASS_DEF, IDENT, KEYWORD_ARG};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// PEP 8 asks for the suffix `Error` on exception classes that are errors, and the standard
/// library ends the others in `Exception`, `Warning`, `Exit` or `Interrupt`. Such a suffix
/// tells readers of `except InvalidInput:` that a type of exception is meant. Checked are
/// classes whose bases are `Exception`, `BaseException` or a name with one of these suffixes. Stubs are
/// not checked, since their names are those of the code they describe.
pub(crate) struct ExceptionNameSuffix(RuleInfo);

impl ExceptionNameSuffix {
    pub(crate) fn new() -> Self {
        Self(info(
            "exception-name-suffix",
            Tier::Strict,
            Level::Note,
            &["style"],
            "an exception class's name does not end in `Error`, `Exception` or `Warning`",
        ))
    }
}

impl Default for ExceptionNameSuffix {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExceptionNameSuffix {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::naming::is_stub(cx.path()) {
            return;
        }
        for class in cx.nodes_of(CLASS_DEF) {
            let Some(name) = class.child_token(IDENT) else { continue };
            if has_suffix(name.text()) {
                continue;
            }
            let Some(args) = class.child(ARG_LIST) else { continue };
            let exception = args.children().filter(|b| b.kind() != KEYWORD_ARG).any(|base| {
                let text = base.text();
                let last = text.rsplit(|&b| b == b'.').next().unwrap_or(text);
                matches!(last, b"Exception" | b"BaseException")
                    || (last.ends_with(b"Error") && last != b"Error")
            });
            if !exception {
                continue;
            }
            let text = String::from_utf8_lossy(name.text()).into_owned();
            let range = name.text_range();
            cx.report_span(
                Span::new(range.start, range.end),
                crate::symbol(class),
                format!("the exception class `{text}` does not end in `Error`, `Exception` or `Warning`"),
            )
            .emit();
        }
    }
}

fn has_suffix(name: &[u8]) -> bool {
    [&b"Error"[..], b"Exception", b"Warning", b"Exit", b"Interrupt", b"Errors", b"Failure", b"Exceptions"]
        .iter()
        .any(|s| name.ends_with(s))
}
