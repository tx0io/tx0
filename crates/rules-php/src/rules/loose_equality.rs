use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{BINARY_EXPR, EQ2, NEQ};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::operation;

/// `$a == $b`: loose comparison converts between types first, and its rules surprise:
/// `'abc' == 0` was true before PHP 8, `'1e3' == '1000'` still is, and `null == false`.
/// `===` compares without conversion.
pub(crate) struct LooseEquality(RuleInfo);

impl LooseEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "loose-equality",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "values are compared with `==` or `!=`, which convert types first",
        ))
    }
}

impl Rule for LooseEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(BINARY_EXPR)
            .filter_map(|e| {
                operation(e)
                    .filter(|o| matches!(o.op.kind(), EQ2 | NEQ))
                    .map(|o| (e, o.op.text_range(), String::from_utf8_lossy(o.op.text()).into_owned()))
            })
            .collect();
        let mut symbols = crate::syntax::Symbols::default();
        for (node, range, op) in found {
            let strict = if op == "==" { "===" } else { "!==" };
            // At the operator: the text of a long chain would make every finding cost as
            // much as the chain.
            let span = tx0_diagnostics::Span::new(range.start, range.end);
            cx.report_span(span, symbols.of(node), format!("`{op}` converts types before comparing"))
                .note(format!("use `{strict}`"))
                .emit();
        }
    }
}
