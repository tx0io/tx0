use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, calls_named};
use crate::syntax::{string_value, unparen};

/// `int("1.5")`, `float("1,5")`, `int("0x1f")`: converting a string literal that is not
/// a number in the form the function reads raises `ValueError` every time. `int` reads
/// whole numbers in base 10 unless given a base, and `float` reads a decimal point, not a
/// comma.
///
/// Checked are string literals given to `int` without a base, and to `float`, with
/// Python's own rules for spaces, signs, underscores and the special values of `float`.
pub(crate) struct UnparsableNumberLiteral(RuleInfo);

impl UnparsableNumberLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "unparsable-number-literal",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`int` or `float` is given a string literal it cannot read as a number",
        ))
    }
}

impl Default for UnparsableNumberLiteral {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a run of digits uses underscores as Python allows: only between digits.
fn digits_ok(s: &str, digit: impl Fn(char) -> bool) -> bool {
    !s.is_empty()
        && !s.starts_with('_')
        && !s.ends_with('_')
        && !s.contains("__")
        && s.chars().all(|c| c == '_' || digit(c))
}

pub(crate) fn reads_as_int(text: &str) -> bool {
    let t = text.trim();
    let t = t.strip_prefix(['+', '-']).unwrap_or(t);
    digits_ok(t, |c| c.is_ascii_digit())
}

pub(crate) fn reads_as_float(text: &str) -> bool {
    let t = text.trim();
    let t = t.strip_prefix(['+', '-']).unwrap_or(t);
    let lower = t.to_ascii_lowercase();
    if matches!(lower.as_str(), "inf" | "infinity" | "nan") {
        return true;
    }
    let (mantissa, exponent) = match lower.split_once('e') {
        Some((m, e)) => (m, Some(e)),
        None => (lower.as_str(), None),
    };
    let mantissa_ok = match mantissa.split_once('.') {
        Some((a, b)) => {
            (a.is_empty() || digits_ok(a, |c| c.is_ascii_digit()))
                && (b.is_empty() || digits_ok(b, |c| c.is_ascii_digit()))
                && !(a.is_empty() && b.is_empty())
        }
        None => digits_ok(mantissa, |c| c.is_ascii_digit()),
    };
    let exponent_ok = exponent.is_none_or(|e| {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        digits_ok(e, |c| c.is_ascii_digit())
    });
    mantissa_ok && exponent_ok
}

impl Rule for UnparsableNumberLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, &["int", "float"]) {
            let Some(args) = Args::of(call) else { continue };
            if args.positional.len() != 1 || !args.keywords.is_empty() || args.unpacked {
                continue;
            }
            let arg = unparen(args.positional[0]);
            let Some(value) = string_value(arg).filter(|v| !v.bytes) else { continue };
            let Ok(text) = String::from_utf8(value.value) else { continue };
            // Digits of other scripts are read too; only ASCII text is judged.
            if !text.is_ascii() {
                continue;
            }
            let ok = if name == "int" { reads_as_int(&text) } else { reads_as_float(&text) };
            if !ok {
                cx.report(
                    arg,
                    format!("`{name}` cannot read {text:?} as a number, so this raises `ValueError`"),
                )
                .emit();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{reads_as_float, reads_as_int};

    #[test]
    fn numbers() {
        for ok in ["1", " 42 ", "-7", "+3", "1_000"] {
            assert!(reads_as_int(ok), "{ok}");
        }
        for bad in ["1.5", "0x1f", "", "1__0", "_1", "abc", "1e3"] {
            assert!(!reads_as_int(bad), "{bad}");
        }
        for ok in ["1.5", ".5", "5.", "1e3", "-1.5E-3", "inf", "-Infinity", "nan", "1_0.5"] {
            assert!(reads_as_float(ok), "{ok}");
        }
        for bad in ["1,5", ".", "e3", "1e", "abc", "1.2.3", ""] {
            assert!(!reads_as_float(bad), "{bad}");
        }
    }
}
