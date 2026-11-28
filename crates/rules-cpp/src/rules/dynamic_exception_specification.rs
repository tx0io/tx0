use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::THROW_SPEC;
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule};

use super::info;

/// `void f() throw(Error);` and `void g() throw();` are dynamic exception specifications. C++17
/// removed the form with types and C++20 the empty one. `noexcept` states that a function does
/// not throw; the fix replaces `throw()` with it.
pub(crate) struct DynamicExceptionSpecification(RuleInfo);

impl DynamicExceptionSpecification {
    pub(crate) fn new() -> Self {
        Self(info(
            "dynamic-exception-specification",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a function declares the exceptions it throws with `throw(...)`, a form later standards removed",
        ))
    }
}

impl Default for DynamicExceptionSpecification {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DynamicExceptionSpecification {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for spec in cx.nodes_of(THROW_SPEC) {
            let empty = spec.child(tx0_cpp::kind::TOKEN_TREE).is_some_and(|t| {
                t.children().next().is_none() && t.child_tokens().all(|tok| matches!(tok.text(), b"(" | b")"))
            });
            let report = cx.report(spec, "this is a dynamic exception specification");
            if empty {
                let range = spec.text_range();
                report
                    .note("`throw()` was removed in C++20; `noexcept` says the same")
                    .fix(
                        Applicability::Safe,
                        "write `noexcept`",
                        vec![Edit {
                            span: Span::new(range.start, range.end),
                            replacement: "noexcept".to_owned(),
                        }],
                    )
                    .emit();
            } else {
                report.note("specifications with types were removed in C++17; leave it out or use `noexcept(false)`").emit();
            }
        }
    }
}
