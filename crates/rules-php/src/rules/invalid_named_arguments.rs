use tx0_php::kind::{ARG_LIST, NAME, NAMED_ARG, SPREAD_ARG};
use tx0_rule::Context;

rule! {
    /// `f(name: 'a', name: 'b')` or `f(name: 'a', 'b')`: a named argument can be given only
    /// once, and positional arguments must come before named ones; PHP stops with a
    /// compile error.
    InvalidNamedArguments,
    "invalid-named-arguments",
    Default,
    Error,
    ["bug"],
    "named arguments are repeated or followed by positional ones",
}

fn check(cx: &mut Context<'_>) {
    if cx.nodes_of(NAMED_ARG).next().is_none() {
        return;
    }
    let mut found = Vec::new();
    for list in cx.nodes_of(ARG_LIST) {
        let mut names: Vec<Vec<u8>> = Vec::new();
        let mut after_named = false;
        for arg in list.children() {
            if arg.kind() == NAMED_ARG {
                after_named = true;
                let Some(name) = arg.child(NAME) else { continue };
                let text = name.text().to_vec();
                if names.contains(&text) {
                    found.push((arg, format!("`{}` is passed twice", String::from_utf8_lossy(&text))));
                }
                names.push(text);
            } else if after_named && arg.kind() != SPREAD_ARG {
                found.push((arg, "a positional argument follows a named one".to_owned()));
            }
        }
    }
    for (arg, message) in found {
        cx.report(arg, message).emit();
    }
}
