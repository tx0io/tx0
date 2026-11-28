//! An `@debug` left in SCSS. It prints during every build.

use tx0_css::Dialect;
use tx0_css::kind::AT_RULE;
use tx0_rule::Context;

use crate::syntax::{at_rule_name, dialect};

declare!(DebugDirective, "debug-directive", Recommended, ["smell"], "an SCSS file prints with @debug");

fn check(cx: &mut Context<'_>) {
    if dialect(cx) != Dialect::SCSS {
        return;
    }
    let found: Vec<_> = cx.nodes_of(AT_RULE).filter(|r| at_rule_name(*r) == "debug").collect();
    for rule in found {
        cx.report(rule, "`@debug` prints on every build").emit();
    }
}
