use tx0_diagnostics::Applicability;
use tx0_rule::{Context, replace};

use crate::syntax::{calls, string_value};

rule! {
    /// `sprintf('Saved.')`: a format without any `%` and without arguments returns the
    /// string as it is, so the call only adds work and noise. The fix writes the string.
    FormatWithoutPlaceholder,
    "format-without-placeholder",
    Strict,
    Note,
    ["style"],
    "`sprintf` is called with a format that has no placeholders",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("sprintf") {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx).filter(|c| c.name() == "sprintf" && c.arg_count() == 1) {
        let Some(arg) = call.arg(0) else { continue };
        if string_value(arg).is_some_and(|f| !f.contains('%')) {
            found.push((call.node, cx.text_of(arg).to_owned()));
        }
    }
    for (node, literal) in found {
        cx.report(node, "this `sprintf` has nothing to format")
            .fix(Applicability::Safe, "use the string", vec![replace(node, literal)])
            .emit();
    }
}
