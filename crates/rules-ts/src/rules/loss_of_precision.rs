use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{LITERAL, NUMBER};

use super::info;
use crate::syntax::number_digits;

/// `9007199254740993` or `0.1000000000000000000001`: a number literal with more precision
/// than a double holds is rounded when the program is read, so the value used is not the
/// one written.
///
/// A literal loses precision when its significant digits differ from those of the double
/// it rounds to, printed with as many digits: `0.1` is fine, because the nearest double
/// prints as `0.1` at one digit, while `9007199254740993` rounds to `9007199254740992`.
/// Literals in other radixes lose precision when they have more than 53 significant bits.
/// Literals too large for a double, which become `Infinity`, and nonzero ones too small,
/// which become `0`, lose all of it. Fractions written with more than 17 significant
/// digits, as mathematical constants often are, cannot be meant exactly and round to the
/// nearest double as intended, so they are not reported; integers are, since an integer
/// that changes is usually an identifier that no longer matches. `AssemblyScript` files,
/// whose `u64` literals are exact, are skipped.
pub(crate) struct LossOfPrecision(RuleInfo);

impl LossOfPrecision {
    pub(crate) fn new() -> Self {
        Self(info(
            "loss-of-precision",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a number literal has more precision than a double holds",
        ))
    }
}

impl Default for LossOfPrecision {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LossOfPrecision {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LITERAL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if assemblyscript(cx.path()) {
            return;
        }
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == NUMBER) else { continue };
            // A decimal of at most 15 digits without an exponent is exact in a double, and so
            // is a legacy octal literal of that length.
            let text = token.text();
            if text.iter().all(|b| b.is_ascii_digit() || *b == b'.')
                && text.iter().filter(|b| b.is_ascii_digit()).count() <= 15
            {
                continue;
            }
            let (digits, radix) = number_digits(token.text());
            let lost = if radix == 10 { decimal_loses(&digits) } else { bits_lose(&digits, radix) };
            if lost == Some(true) {
                let mut text = String::from_utf8_lossy(token.text()).into_owned();
                if text.len() > 24 {
                    // Long literals are shortened in the message; the finding shows them whole.
                    text = format!("{}...", text.chars().take(20).collect::<String>());
                }
                cx.report(literal, format!("`{text}` cannot be represented exactly and is rounded"))
                    .note("a double holds about 16 significant decimal digits")
                    .emit();
            }
        }
    }
}

/// Whether a file is `AssemblyScript`, which compiles TypeScript syntax to WebAssembly with
/// 64-bit integer types: by convention its sources are in an `assembly` directory or end
/// in `.asm.ts`.
fn assemblyscript(path: &str) -> bool {
    path.ends_with(".asm.ts") || path.split('/').rev().skip(1).any(|part| part == "assembly")
}

/// Whether a decimal literal, without separators, changes when rounded to a double.
fn decimal_loses(literal: &str) -> Option<bool> {
    let value: f64 = literal.parse().ok()?;
    let (mantissa, _) = literal.split_once('e').unwrap_or((literal, ""));
    let written = significant(mantissa);
    if written.is_empty() {
        return Some(false);
    }
    if !value.is_finite() || value == 0.0 {
        return Some(true);
    }
    if written.len() > 17 && mantissa.contains('.') {
        return Some(false);
    }
    let precision = written.len() - 1;
    let printed = format!("{value:.precision$e}");
    let (mantissa, _) = printed.split_once('e')?;
    Some(significant(mantissa) != written)
}

/// The significant digits of a decimal mantissa: without the point and without leading or
/// trailing zeros.
fn significant(mantissa: &str) -> String {
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    digits.trim_start_matches('0').trim_end_matches('0').to_owned()
}

/// Whether an integer literal in base 2, 8 or 16 has more significant bits than a double
/// holds, or more than fit in one at all.
fn bits_lose(digits: &str, radix: u32) -> Option<bool> {
    let per_digit = radix.trailing_zeros();
    let mut bits = String::new();
    for digit in digits.chars() {
        let value = digit.to_digit(radix)?;
        for shift in (0..per_digit).rev() {
            bits.push(if value >> shift & 1 == 1 { '1' } else { '0' });
        }
    }
    let bits = bits.trim_start_matches('0');
    let length = bits.len();
    let significant = bits.trim_end_matches('0').len();
    Some(length > 1024 || significant > 53)
}

#[cfg(test)]
mod tests {
    use super::{assemblyscript, bits_lose, decimal_loses};

    #[test]
    fn assemblyscript_sources_are_recognised() {
        assert!(assemblyscript("assembly/hash/xxhash64.asm.ts"));
        assert!(assemblyscript("packages/wasm/assembly/index.ts"));
        assert!(!assemblyscript("src/assembly.ts"));
        assert!(!assemblyscript("src/lib/fnv1a.ts"));
    }

    #[test]
    fn decimals() {
        for exact in [
            "0",
            "0.1",
            "1.5",
            "9007199254740992",
            "1e21",
            "100000000000000000000000",
            "5e-324",
            "0.000",
            "0.0640568928626056260850430826247450385909",
        ] {
            assert_eq!(decimal_loses(exact), Some(false), "{exact}");
        }
        for rounded in ["9007199254740993", "2.0000000000000003", "1e400", "1e-400", "12345678901234567890"] {
            assert_eq!(decimal_loses(rounded), Some(true), "{rounded}");
        }
    }

    #[test]
    fn other_radixes() {
        assert_eq!(bits_lose("1fffffffffffff", 16), Some(false));
        assert_eq!(bits_lose("20000000000000", 16), Some(false));
        assert_eq!(bits_lose("20000000000001", 16), Some(true));
        assert_eq!(bits_lose("777", 8), Some(false));
    }
}
