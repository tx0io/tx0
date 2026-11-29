//! An at-rule that CSS does not define, such as `@medai`. The browser skips it with its
//! block. Runs on plain CSS only; SCSS and Less have at-rules of their own.

use tx0_css::Dialect;
use tx0_css::kind::{AT_KEYWORD, AT_RULE};
use tx0_rule::Context;

use crate::data::{AT_RULES, listed, unprefixed};
use crate::syntax::{at_rule_name, dialect};

declare!(
    UnknownAtRule,
    "unknown-at-rule",
    Recommended,
    ["bug"],
    "a stylesheet uses an at-rule that does not exist"
);

fn check(cx: &mut Context<'_>) {
    if dialect(cx) != Dialect::CSS {
        return;
    }
    let rules: Vec<_> = cx.nodes_of(AT_RULE).collect();
    for rule in rules {
        let name = at_rule_name(rule);
        if listed(AT_RULES, &name) || unprefixed(&name).1 {
            continue;
        }
        if let Some(keyword) = rule.child_token(AT_KEYWORD) {
            let range = keyword.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(rule),
                format!("`@{name}` is not a CSS at-rule"),
            )
            .emit();
        }
    }
}
