use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, calls, string_value};

/// `sprintf('%s of %s', $done)`: the number of values after a literal format string must
/// cover its conversions. Too few is an `ArgumentCountError` in PHP 8; too many means a
/// value meant for the output is silently left out. Positional conversions such as `%2$s`
/// count by their highest position.
pub(crate) struct FormatArguments(RuleInfo);

impl FormatArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "format-arguments",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a printf-style call has a different number of values than its format string asks for",
        ))
    }
}

/// The number of values a format string takes, or `None` if it cannot be read.
pub(crate) fn conversions(format: &str) -> Option<usize> {
    let bytes = format.as_bytes();
    let mut i = 0;
    let mut sequential = 0;
    let mut highest = 0;
    while i < bytes.len() {
        if bytes[i] != b'%' {
            i += 1;
            continue;
        }
        i += 1;
        if bytes.get(i) == Some(&b'%') {
            i += 1;
            continue;
        }
        // Argument number: digits followed by `$`.
        let start = i;
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        let position = if bytes.get(i) == Some(&b'$') && i > start {
            let n: usize = format[start..i].parse().ok()?;
            i += 1;
            Some(n)
        } else {
            i = start;
            None
        };
        // Flags, with `'` taking the next character as padding.
        loop {
            match bytes.get(i) {
                Some(b'-' | b'+' | b' ' | b'0') => i += 1,
                Some(b'\'') => i += 2,
                _ => break,
            }
        }
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if bytes.get(i) == Some(&b'.') {
            i += 1;
            while bytes.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
        }
        match bytes.get(i) {
            Some(
                b'b' | b'c' | b'd' | b'e' | b'E' | b'f' | b'F' | b'g' | b'G' | b'h' | b'H' | b'o' | b's'
                | b'u' | b'x' | b'X',
            ) => {}
            _ => return None,
        }
        i += 1;
        match position {
            Some(n) => highest = highest.max(n),
            None => sequential += 1,
        }
    }
    Some(highest.max(sequential))
}

impl Rule for FormatArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<Call<'_>> = calls(cx)
            .filter(|c| matches!(c.name(), "sprintf" | "printf" | "fprintf"))
            .filter(|c| !c.has_unusual_args())
            .collect();
        for call in found {
            let skip = usize::from(call.name() == "fprintf");
            let Some(format) = call.arg(skip).and_then(string_value) else { continue };
            let Some(wanted) = conversions(&format) else { continue };
            let given = call.arg_count() - skip - 1;
            if given == wanted {
                continue;
            }
            let name = call.name().to_owned();
            let note = if given < wanted {
                "PHP 8 throws an ArgumentCountError when values are missing"
            } else {
                "the values without a conversion are not printed"
            };
            cx.report(
                call.node,
                format!("the format of `{name}` takes {wanted} values, but {given} are given"),
            )
            .note(note)
            .emit();
        }
    }
}
