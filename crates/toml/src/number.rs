//! Integers and floats.
//!
//! Both are checked against TOML's grammar before any conversion: underscores only between
//! digits, no leading zeros in decimal numbers, signs only on decimal numbers, and digits on
//! both sides of a decimal point. Integers must fit in 64 bits and floats must be finite
//! unless written as `inf`.

use crate::ErrorKind;
use crate::Value;

/// Why a number is invalid, at an offset into it.
pub(crate) struct Invalid {
    pub(crate) kind: ErrorKind,
    pub(crate) at: usize,
    pub(crate) message: &'static str,
}

fn invalid(at: usize, message: &'static str) -> Invalid {
    Invalid { kind: ErrorKind::InvalidNumber, at, message }
}

/// Reads an integer or a float, which must make up all of `text`.
pub(crate) fn parse(text: &[u8]) -> Result<Value, Invalid> {
    let (negative, unsigned) = match text {
        [b'-', rest @ ..] => (true, rest),
        [b'+', rest @ ..] => (false, rest),
        _ => (false, text),
    };
    let sign = text.len() - unsigned.len();
    match unsigned {
        b"inf" => return Ok(Value::Float(if negative { f64::NEG_INFINITY } else { f64::INFINITY })),
        b"nan" => return Ok(Value::Float(if negative { -f64::NAN } else { f64::NAN })),
        _ => {}
    }
    let radix = match unsigned {
        [b'0', b'x', ..] => 16,
        [b'0', b'o', ..] => 8,
        [b'0', b'b', ..] => 2,
        _ if unsigned.iter().any(|b| matches!(b, b'.' | b'e' | b'E')) => return float(text, sign),
        _ => return decimal(unsigned, sign, negative).map(Value::Integer),
    };
    if sign > 0 {
        return Err(invalid(0, "only decimal integers can have a sign"));
    }
    radix_integer(&unsigned[2..], 2, radix).map(Value::Integer)
}

/// Checks that `text`, found at `offset`, is digits with single underscores between them,
/// and returns the digits.
fn digits(
    text: &[u8],
    offset: usize,
    is_digit: impl Fn(u8) -> bool,
) -> Result<impl Iterator<Item = u8> + '_, Invalid> {
    let mut previous = None;
    for (i, &byte) in text.iter().enumerate() {
        match byte {
            b'_' if previous.is_some_and(&is_digit) && text.get(i + 1).is_some_and(|&b| is_digit(b)) => {}
            b'_' => return Err(invalid(offset + i, "an underscore must stand between two digits")),
            b if is_digit(b) => {}
            _ => return Err(invalid(offset + i, "expected a digit")),
        }
        previous = Some(byte);
    }
    if text.is_empty() {
        return Err(invalid(offset, "expected a digit"));
    }
    Ok(text.iter().copied().filter(|&b| b != b'_'))
}

fn out_of_range() -> Invalid {
    Invalid { kind: ErrorKind::OutOfRange, at: 0, message: "the integer does not fit in 64 bits" }
}

/// A decimal integer without its sign, which was `sign` bytes long.
fn decimal(text: &[u8], sign: usize, negative: bool) -> Result<i64, Invalid> {
    if text.len() > 1 && text[0] == b'0' && matches!(text[1], b'0'..=b'9' | b'_') {
        return Err(invalid(sign, "leading zeros are not allowed"));
    }
    // Accumulating towards the sign covers `i64::MIN`, which has no positive counterpart.
    let mut value: i64 = 0;
    for digit in digits(text, sign, |b| b.is_ascii_digit())? {
        let digit = i64::from(digit - b'0');
        value = value.checked_mul(10).ok_or_else(out_of_range)?;
        value = if negative { value.checked_sub(digit) } else { value.checked_add(digit) }
            .ok_or_else(out_of_range)?;
    }
    Ok(value)
}

/// The digits after `0x`, `0o` or `0b`, found at `offset`.
fn radix_integer(text: &[u8], offset: usize, radix: u32) -> Result<i64, Invalid> {
    let mut value: i64 = 0;
    for digit in digits(text, offset, |b| char::from(b).is_digit(radix))? {
        let digit = i64::from(char::from(digit).to_digit(radix).unwrap_or(0));
        value = value
            .checked_mul(i64::from(radix))
            .and_then(|v| v.checked_add(digit))
            .ok_or_else(out_of_range)?;
    }
    Ok(value)
}

/// A float with its sign, which was `sign` bytes long.
fn float(text: &[u8], sign: usize) -> Result<Value, Invalid> {
    let decimal_digit = |b: u8| b.is_ascii_digit();
    let end_of = |from: usize, stop: &[u8]| {
        text[from..].iter().position(|b| stop.contains(b)).map_or(text.len(), |i| from + i)
    };
    let integer_end = end_of(sign, b".eE");
    let integer = &text[sign..integer_end];
    if integer.len() > 1 && integer[0] == b'0' && matches!(integer[1], b'0'..=b'9' | b'_') {
        return Err(invalid(sign, "leading zeros are not allowed"));
    }
    let _ = digits(integer, sign, decimal_digit)?;
    let mut at = integer_end;
    if text.get(at) == Some(&b'.') {
        let end = end_of(at + 1, b"eE");
        if end == at + 1 {
            return Err(invalid(at + 1, "expected digits after the decimal point"));
        }
        let _ = digits(&text[at + 1..end], at + 1, decimal_digit)?;
        at = end;
    }
    if matches!(text.get(at), Some(b'e' | b'E')) {
        at += 1;
        if matches!(text.get(at), Some(b'+' | b'-')) {
            at += 1;
        }
        let _ = digits(&text[at..], at, decimal_digit)?;
    }
    let cleaned: String = text.iter().filter(|&&b| b != b'_').map(|&b| char::from(b)).collect();
    match cleaned.parse::<f64>() {
        Ok(value) if value.is_finite() => Ok(Value::Float(value)),
        Ok(_) => {
            Err(Invalid { kind: ErrorKind::OutOfRange, at: 0, message: "the float is too large for 64 bits" })
        }
        Err(_) => Err(invalid(0, "invalid float")),
    }
}
