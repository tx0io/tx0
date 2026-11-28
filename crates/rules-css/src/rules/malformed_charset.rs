//! An `@charset` written other than exactly `@charset "name";`, with one space and double
//! quotes. Browsers match those bytes literally and ignore anything else.

use tx0_css::kind::AT_RULE;
use tx0_rule::Context;

use crate::syntax::at_rule_name;

declare!(
    MalformedCharset,
    "malformed-charset",
    Default,
    ["bug"],
    "an @charset is not written in the one form browsers read"
);

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(AT_RULE)
        .filter(|r| at_rule_name(*r) == "charset")
        .filter(|r| {
            let text = String::from_utf8_lossy(r.text()).into_owned();
            let rest = text.strip_prefix("@charset \"").and_then(|r| r.strip_suffix('"'));
            rest.is_none_or(|name| name.contains(['"', ' ']))
        })
        .collect();
    for rule in found {
        cx.report(rule, "write `@charset \"UTF-8\";` exactly, with double quotes").emit();
    }
}
