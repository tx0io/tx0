use tx0_rule::Context;
use tx0_rust::kind::{FN, IMPL, MACRO_CALL, METHOD_CALL_EXPR, REF_EXPR, SELF_KW};
use tx0_syntax::SyntaxNode;

use crate::syntax::{
    MethodCall, is_type, item_name, macro_args, macro_name, path_text, simple_name, string_literal, unparen,
};

declare! {
    /// A `Display` implementation that formats `self` with `{}`, or calls `self.to_string()`,
    /// calls itself: `to_string` and `{}` go through `Display::fmt`, which recurses until the
    /// stack overflows. The same goes for `{:?}` in a `Debug` implementation. The fields
    /// were meant.
    RecursiveDisplay, "recursive-display", Default, Error, ["bug"],
    "a `Display` or `Debug` implementation formats `self` with itself"
}

fn is_self(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    let expr = if expr.kind() == REF_EXPR { expr.first_child().map_or(expr, unparen) } else { expr };
    simple_name(expr) == Some("self")
}

impl RecursiveDisplay {
    fn run(cx: &mut Context<'_>) {
        for item in cx.nodes_of(IMPL) {
            let types: Vec<_> = item.children().filter(|c| is_type(c.kind())).collect();
            let [tr, _] = types.as_slice() else { continue };
            let trait_name = path_text(*tr).rsplit("::").next().unwrap_or("").to_owned();
            let placeholder = match trait_name.as_str() {
                "Display" => "{}",
                "Debug" => "{:?}",
                _ => continue,
            };
            for function in item.descendants().filter(|d| d.kind() == FN && item_name(*d) == Some("fmt")) {
                for node in function.descendants() {
                    let recursive = match node.kind() {
                        METHOD_CALL_EXPR => {
                            trait_name == "Display"
                                && MethodCall::of(node)
                                    .is_some_and(|c| c.named("to_string") && is_self(c.receiver))
                        }
                        MACRO_CALL => {
                            let Some(name) = macro_name(node) else { continue };
                            let Some(args) = macro_args(node) else { continue };
                            let skip = usize::from(name == "write" || name == "writeln");
                            let template = args.get(skip).and_then(|t| string_literal(*t)).unwrap_or("");
                            matches!(name, "write" | "writeln" | "format")
                                && template == placeholder
                                && args.len() == skip + 2
                                && is_self(args[skip + 1])
                        }
                        _ => false,
                    };
                    if recursive {
                        cx.report(node, format!("this formats `self` with its own `{trait_name}` implementation, which recurses forever")).emit();
                    }
                }
            }
        }
        let _ = SELF_KW;
    }
}
