//! A function that CSS does not define, such as `rbg()` or `translatey()` misspelled as
//! `transalteY()`. The declaration is dropped. Runs on plain CSS; in SCSS and Less,
//! functions may be defined by the stylesheet. Tailwind's `theme()` and `screen()`, which
//! its build replaces, and `from()`, `to()` and `color-stop()` inside `-webkit-gradient()`
//! are known.

use tx0_css::Dialect;
use tx0_css::kind::{FUNCTION, PSEUDO_ARGS, VALUE};
use tx0_rule::Context;

use crate::data::{FUNCTIONS, listed, unprefixed};
use crate::syntax::{dialect, function_name};

declare!(
    UnknownFunction,
    "unknown-function",
    Recommended,
    ["bug"],
    "a value calls a function that does not exist"
);

fn check(cx: &mut Context<'_>) {
    if dialect(cx) != Dialect::CSS {
        return;
    }
    let found: Vec<_> = cx
        .nodes_of(FUNCTION)
        .filter(|f| {
            f.ancestors().any(|a| a.kind() == VALUE) && !f.ancestors().any(|a| a.kind() == PSEUDO_ARGS)
        })
        .filter_map(|f| {
            let name = function_name(f);
            let known = !name.is_empty()
                && (listed(FUNCTIONS, &name)
                    || unprefixed(&name).1
                    || name.starts_with("--")
                    || matches!(name.as_str(), "theme" | "screen")
                    || matches!(name.as_str(), "from" | "to" | "color-stop")
                        && f.ancestors()
                            .any(|a| a.kind() == FUNCTION && function_name(a) == "-webkit-gradient"));
            (!known).then_some((f, name))
        })
        .collect();
    for (function, name) in found {
        cx.report(function, format!("`{name}()` is not a CSS function")).emit();
    }
}
