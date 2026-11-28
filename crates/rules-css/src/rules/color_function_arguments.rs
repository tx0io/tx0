//! `rgb()`, `rgba()`, `hsl()` or `hsla()` with a number of components other than three
//! colors and an optional alpha, as `rgb(255, 0)`. The color is invalid.

use tx0_css::kind::{DIMENSION, FUNCTION, IDENT, NUMBER, PERCENTAGE};
use tx0_rule::Context;

use crate::syntax::function_name;

declare!(
    ColorFunctionArguments,
    "color-function-arguments",
    Default,
    ["bug"],
    "a color function has the wrong number of components"
);

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for function in cx.nodes_of(FUNCTION) {
        let name = function_name(function);
        if !matches!(name.as_str(), "rgb" | "rgba" | "hsl" | "hsla") || function.children().next().is_some() {
            continue;
        }
        let tokens: Vec<_> = function.child_tokens().skip(2).collect();
        if tokens.iter().any(|t| t.kind() == IDENT && t.text() != b"none" || !matches!(t.kind(), k if k == NUMBER || k == PERCENTAGE || k == DIMENSION || k == tx0_css::kind::COMMA || k == tx0_css::kind::SLASH || k == tx0_css::kind::R_PAREN || k == IDENT)) {
            continue;
        }
        let components = tokens
            .iter()
            .filter(|t| [NUMBER, PERCENTAGE, DIMENSION].contains(&t.kind()) || t.kind() == IDENT)
            .count();
        if !(components == 3 || components == 4) {
            found.push((function, name, components));
        }
    }
    for (function, name, components) in found {
        cx.report(
            function,
            format!("`{name}()` has {components} components; it takes three and an optional alpha"),
        )
        .emit();
    }
}
