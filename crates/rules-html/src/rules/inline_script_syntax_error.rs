//! An inline script that is not valid JavaScript. The browser rejects the whole script
//! when the page loads, so none of it runs. Scripts with template code or with the old
//! `<!--` hiding are not parsed.

use tx0_diagnostics::Span;
use tx0_rule::Context;

use crate::script::Scripts;

declare!(
    InlineScriptSyntaxError,
    "inline-script-syntax-error",
    Default,
    ["bug"],
    "an inline script has a syntax error"
);

fn check(cx: &mut Context<'_>) {
    let scripts = Scripts::of(cx);
    for script in &scripts.0 {
        let Some(tree) = &script.tree else { continue };
        let Some(error) = tree.errors().first() else { continue };
        let (start, end) =
            (script.offset + error.range.start, script.offset + error.range.end.max(error.range.start));
        let symbol = crate::symbol(cx.tree().node(tx0_syntax::NodeId::ROOT));
        cx.report_span(
            Span::new(start, end),
            symbol,
            format!("the script does not parse: {}", error.message),
        )
        .emit();
    }
}
