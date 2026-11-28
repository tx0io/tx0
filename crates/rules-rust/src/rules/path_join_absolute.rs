use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `Path::join` with an absolute path returns that path: `base.join("/etc/app.toml")` is
    /// `/etc/app.toml`, whatever `base` was. A relative component, without the leading `/`, was
    /// usually meant.
    PathJoinAbsolute, "path-join-absolute", Recommended, Warning, ["bug"],
    "a path is joined with a string that starts with `/`, which replaces the path instead of extending it"
}

impl PathJoinAbsolute {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !(c.named("join") || c.named("push")) || c.arg_count() != 1 {
                continue;
            }
            let Some(value) = c.arguments().next().and_then(string_literal) else { continue };
            let looks_like_path = value.len() > 1
                && value.starts_with('/')
                && value[1..].chars().next().is_some_and(char::is_alphanumeric);
            if !looks_like_path {
                continue;
            }
            // `push` on a `String` and `join` on string slices take separators, not paths.
            let receiver = cx.text_of(c.receiver).to_ascii_lowercase();
            if c.named("push") && !receiver.contains("path")
                || !receiver.contains("path")
                    && !receiver.contains("dir")
                    && !receiver.contains("root")
                    && !receiver.contains("base")
            {
                continue;
            }
            cx.report(call, format!("joining `{value}` replaces the path, since it is absolute"))
                .note("drop the leading `/` to extend the path")
                .emit();
        }
    }
}
