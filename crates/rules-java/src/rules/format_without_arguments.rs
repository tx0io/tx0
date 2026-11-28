use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Applicability;
use tx0_rule::replace;

use super::support::{calls_named, string_value};

/// `String.format("Done")` parses a format to return the literal; `String.format("%s", x)`
/// does what `String.valueOf(x)` does. Both make the reader look for formatting that is not
/// there.
///
/// Reported is `String.format` with a string literal and no further arguments, when the
/// literal has no `%`, and `String.format("%s", x)`. The fix for the first writes the
/// literal.
pub(crate) struct FormatWithoutArguments(RuleInfo);

impl FormatWithoutArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "format-without-arguments",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`String.format` is called with a format that has no specifiers, or only `%s` of one argument, where the literal or `String.valueOf` says it directly",
        ))
    }
}

impl Default for FormatWithoutArguments {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FormatWithoutArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["format"]) {
            if call.receiver.is_none_or(|r| r.text() != b"String") {
                continue;
            }
            let mut args = call.arguments();
            let Some(first) = args.next() else { continue };
            let Some(format) = string_value(first) else { continue };
            match call.arg_count() {
                1 if !format.contains('%') => found.push((node, Some(first))),
                2 if format == "%s" => found.push((node, None)),
                _ => {}
            }
        }
        for (node, literal) in found {
            match literal {
                Some(literal) => {
                    let text = cx.text_of(literal).to_owned();
                    cx.report(node, "this format has nothing to fill in")
                        .fix(Applicability::Safe, "use the literal", vec![replace(node, text)])
                        .emit();
                }
                None => cx.report(node, "formatting one value with `%s` is `String.valueOf`").emit(),
            }
        }
    }
}
