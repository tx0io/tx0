use tx0_php::kind::*;
use tx0_rule::Context;

use super::report_input;

rule! {
    /// `new $_GET['type']()` or `$class::create()` with `$class` from the request: the
    /// sender chooses which class is loaded and instantiated, which runs its constructor
    /// and autoloader with arguments of their choice. Map the input to a fixed list of
    /// classes.
    ClassFromRequest,
    "class-from-request",
    Default,
    Error,
    ["security", "cwe-470"],
    "a class to instantiate or call is chosen by request input",
}

fn check(cx: &mut Context<'_>) {
    let mut sinks = Vec::new();
    for new in cx.nodes_of(NEW_EXPR) {
        if let Some(class) = new.first_child().filter(|c| !matches!(c.kind(), NAME_EXPR | ANON_CLASS)) {
            sinks.push((new, class));
        }
    }
    for kind in [STATIC_CALL, CLASS_CONST, STATIC_PROPERTY] {
        for node in cx.nodes_of(kind) {
            if let Some(class) = node.first_child().filter(|c| !matches!(c.kind(), NAME_EXPR)) {
                sinks.push((node, class));
            }
        }
    }
    for (node, class) in sinks {
        report_input(cx, node, class, "the class name", "map the input to a fixed list of classes");
    }
}
