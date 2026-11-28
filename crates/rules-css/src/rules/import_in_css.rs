//! `@import` in a plain CSS file. The browser finds the imported file only after
//! downloading this one, so the two load one after the other instead of in parallel.

use tx0_css::Dialect;
use tx0_css::kind::AT_RULE;
use tx0_rule::Context;

use crate::syntax::{at_rule_name, dialect};

declare!(ImportInCss, "import-in-css", Strict, ["performance"], "a stylesheet loads another with @import");

fn check(cx: &mut Context<'_>) {
    if dialect(cx) != Dialect::CSS {
        return;
    }
    let found: Vec<_> = cx.nodes_of(AT_RULE).filter(|r| at_rule_name(*r) == "import").collect();
    for rule in found {
        cx.report(rule, "`@import` delays loading; link the stylesheets from the page or bundle them").emit();
    }
}
