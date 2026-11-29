use tx0_c::kind::INT_LITERAL;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function};
use crate::scope::Scopes;
use crate::syntax::{Call, int_literal, literal_token, one_line, unparen};

/// `memset(p, n, 0)`: the length is zero, so nothing is written. The value and the length
/// were swapped: `memset(p, 0, n)` was meant.
///
/// The function must be the C library's, and the length the literal `0` with a value that
/// is not one. A fix that swaps the two is offered, but not applied without asking, since
/// it changes what the program does.
pub(crate) struct MemsetSwapped(RuleInfo);

impl MemsetSwapped {
    pub(crate) fn new() -> Self {
        Self(info(
            "memset-swapped",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`memset` is called with a length of zero, its last two arguments swapped",
        ))
    }
}

impl Default for MemsetSwapped {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MemsetSwapped {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).text(&["memset"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("memset") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(tx0_c::kind::CALL_EXPR).filter_map(Call::of) {
            if call.name() != b"memset" || !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let [_, value, length] = args.as_slice() else { continue };
            if !is_zero(*length) || is_zero(*value) || !as_written(&scopes, call.node) {
                continue;
            }
            let (value_text, length_text) = (one_line(cx, *value), one_line(cx, *length));
            cx.report(
                call.node,
                format!("`memset` writes zero bytes here; `{value_text}` looks like the length"),
            )
            .note("the second argument is the value to write, the third the number of bytes")
            .fix(
                Applicability::Unsafe,
                "swap the value and the length",
                vec![tx0_rule::replace(*value, length_text), tx0_rule::replace(*length, value_text)],
            )
            .emit();
        }
    }
}

fn is_zero(expr: SyntaxNode<'_>) -> bool {
    literal_token(unparen(expr))
        .filter(|t| t.kind() == INT_LITERAL)
        .and_then(|t| int_literal(t.text()))
        .is_some_and(|(v, _, _)| v == 0)
}
