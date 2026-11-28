//! `var()` with a name that does not start with `--`, as `var(primary)`. Only custom
//! properties can be read with `var()`; the declaration is dropped.

use tx0_css::kind::{FUNCTION, IDENT};
use tx0_rule::Context;

use crate::syntax::function_name;

declare!(
    VarWithoutDashes,
    "var-without-dashes",
    Default,
    ["bug"],
    "var() names a property that is not a custom property"
);

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(FUNCTION)
        .filter(|f| function_name(*f) == "var")
        .filter_map(|f| {
            let first = f.elements().nth(2)?.into_token()?;
            (first.kind() == IDENT && !first.text().starts_with(b"--"))
                .then_some((f, String::from_utf8_lossy(first.text()).into_owned()))
        })
        .collect();
    for (function, name) in found {
        cx.report(function, format!("`var({name})` needs a custom property name such as `--{name}`")).emit();
    }
}
