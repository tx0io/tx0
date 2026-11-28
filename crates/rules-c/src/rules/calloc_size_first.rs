use tx0_c::kind::SIZEOF_EXPR;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::{Calls, constant};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `calloc(sizeof(struct item), count)`: `calloc` takes the number of elements first and
/// the size of one second. The product is the same, but the order is what tools that
/// check bounds read, and it says what the call allocates. The fix swaps the arguments.
///
/// The first argument must be a `sizeof` and the second neither a `sizeof` nor a constant.
pub(crate) struct CallocSizeFirst(RuleInfo);

impl CallocSizeFirst {
    pub(crate) fn new() -> Self {
        Self(info(
            "calloc-size-first",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "`calloc` is given the size of an element first and the number of elements second",
        ))
    }
}

impl Default for CallocSizeFirst {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CallocSizeFirst {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["calloc"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"calloc") {
            return;
        }
        for call in Calls::named(cx, &[b"calloc"]) {
            let Some(args) = call.arguments() else { continue };
            let [size, count] = args.as_slice() else { continue };
            if unparen(*size).kind() != SIZEOF_EXPR || unparen(*count).kind() == SIZEOF_EXPR {
                continue;
            }
            if constant(*count).is_some() || !as_written(&scopes, call.node) {
                continue;
            }
            let (a, b) = (cx.text_of(*size).to_owned(), cx.text_of(*count).to_owned());
            let span = |n: tx0_syntax::SyntaxNode<'_>| Span::new(n.text_range().start, n.text_range().end);
            cx.report(*size, "the size of an element comes first here, where `calloc` takes the count")
                .fix(
                    Applicability::Safe,
                    "swap the arguments",
                    vec![
                        Edit { span: span(*size), replacement: b },
                        Edit { span: span(*count), replacement: a },
                    ],
                )
                .emit();
        }
    }
}
