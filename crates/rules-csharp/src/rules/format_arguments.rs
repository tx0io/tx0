use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ARRAY_CREATION, COLLECTION_EXPR, IMPLICIT_ARRAY_CREATION, INTERPOLATED_STRING, LITERAL,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{calls_named, is_string_literal, string_value, unparen};
use crate::types::{is_array, type_of};

/// `string.Format("{0} of {1}", done)` throws `FormatException` at run time: the string asks
/// for two arguments and gets one. The same holds for `Console.WriteLine`,
/// `StringBuilder.AppendFormat` and `TextWriter.Write` with a format, and for unbalanced
/// braces. Only calls whose format is a string literal and whose arguments are listed one by
/// one are checked.
pub(crate) struct FormatArguments(RuleInfo);

impl FormatArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "format-arguments",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a composite format string refers to more arguments than are passed, or is malformed",
        ))
    }
}

impl Default for FormatArguments {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FormatArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Format", "WriteLine", "Write", "AppendFormat"]) {
            let format_first = call.named("Format")
                && call.receiver_is(&["string", "String", "System.String"])
                || call.named("AppendFormat")
                || (call.named("WriteLine") || call.named("Write"))
                    && call.receiver_is(&["Console", "System.Console"]);
            if !format_first {
                continue;
            }
            let args: Vec<SyntaxNode<'_>> = call.arguments().collect();
            // A format provider may come first.
            let start = usize::from(
                args.first().is_some_and(|a| !is_string_literal(*a))
                    && args.get(1).is_some_and(|a| is_string_literal(*a)),
            );
            let Some(format) = args.get(start) else { continue };
            let Some(value) = string_value(*format) else { continue };
            let given = args.len() - start - 1;
            if (call.named("WriteLine") || call.named("Write")) && given == 0 {
                continue;
            }
            if given == 1 && args.last().is_some_and(|a| maybe_array(*a)) {
                continue;
            }
            match format_holes(&value) {
                None => {
                    cx.report(*format, "this format string has unbalanced braces and throws at run time")
                        .emit();
                }
                Some(wanted) if wanted > given => {
                    cx.report(
                        call.node,
                        format!("the format refers to {wanted} arguments but {given} are passed"),
                    )
                    .emit();
                }
                Some(_) => {}
            }
        }
    }
}

/// The holes of a composite format string: the highest index used plus one, or `None`
/// when the string is malformed, as with an unmatched brace.
pub(crate) fn format_holes(format: &str) -> Option<usize> {
    let bytes = format.as_bytes();
    let mut i = 0;
    let mut count = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'{' if bytes.get(i + 1) == Some(&b'{') => i += 2,
            b'}' if bytes.get(i + 1) == Some(&b'}') => i += 2,
            b'{' => {
                let end = format[i..].find('}')? + i;
                let inner = &format[i + 1..end];
                let digits: String = inner.trim_start().chars().take_while(char::is_ascii_digit).collect();
                let index: usize = digits.parse().ok()?;
                count = count.max(index + 1);
                i = end + 1;
            }
            b'}' => return None,
            _ => i += 1,
        }
    }
    Some(count)
}

/// Whether an argument may be an array that supplies all format arguments.
fn maybe_array(arg: SyntaxNode<'_>) -> bool {
    let arg = unparen(arg);
    if [ARRAY_CREATION, IMPLICIT_ARRAY_CREATION, COLLECTION_EXPR].contains(&arg.kind()) {
        return true;
    }
    match type_of(arg) {
        Some(t) => is_array(&t),
        None => !(arg.kind() == LITERAL || arg.kind() == INTERPOLATED_STRING),
    }
}
