//! Evaluation of `#if` expressions, in `intmax_t` and `uintmax_t` (64 bits), as GCC does.
//!
//! Integers are signed unless a suffix or their size makes them unsigned, and an operation
//! is unsigned if one of its operands is. Identifiers left after replacement are 0, and in
//! C23 `true` and `false` are 1 and 0. Division by zero is an error only where it is
//! evaluated, so `0 && 1 / 0` is fine.

use crate::intern::{Interner, sym};
use crate::token::{Kind, Token};

pub(crate) struct Context<'a> {
    pub(crate) interner: &'a Interner,
    pub(crate) c23: bool,
    pub(crate) unsigned_char: bool,
}

#[derive(Clone, Copy, Debug)]
struct Value {
    bits: u64,
    unsigned: bool,
}

impl Value {
    fn signed(v: i64) -> Self {
        Self { bits: v.cast_unsigned(), unsigned: false }
    }

    fn truth(b: bool) -> Self {
        Self::signed(i64::from(b))
    }

    fn is_true(self) -> bool {
        self.bits != 0
    }
}

struct Eval<'a, 'c> {
    tokens: &'a [Token],
    pos: usize,
    context: &'a Context<'c>,
    /// Operators and parentheses the parser is inside of, against [`MAX_NESTING`].
    depth: u32,
}

/// How deeply an expression may nest parentheses, unary and conditional operators. The
/// parser recurses once per level, so without a limit a long enough line would overflow
/// the stack.
const MAX_NESTING: u32 = 256;

/// The value of the expression, as bits.
pub(crate) fn evaluate(tokens: &[Token], context: &Context<'_>) -> Result<u64, String> {
    let mut eval = Eval { tokens, pos: 0, context, depth: 0 };
    let value = eval.conditional(true)?;
    if eval.pos < tokens.len() {
        let t = tokens[eval.pos];
        return Err(format!(
            "missing binary operator before token \"{}\"",
            String::from_utf8_lossy(context.interner.get(t.sym))
        ));
    }
    Ok(value.bits)
}

/// Binding power of binary operators; higher binds tighter.
fn precedence(kind: Kind) -> Option<u8> {
    Some(match kind {
        Kind::Comma => 1,
        Kind::PipePipe => 3,
        Kind::AmpAmp => 4,
        Kind::Pipe => 5,
        Kind::Caret => 6,
        Kind::Amp => 7,
        Kind::EqEq | Kind::Ne => 8,
        Kind::Lt | Kind::Gt | Kind::Le | Kind::Ge => 9,
        Kind::Shl | Kind::Shr => 10,
        Kind::Plus | Kind::Minus => 11,
        Kind::Star | Kind::Slash | Kind::Percent => 12,
        _ => return None,
    })
}

impl Eval<'_, '_> {
    fn peek(&self) -> Option<Token> {
        self.tokens.get(self.pos).copied()
    }

    fn spelling(&self, t: Token) -> String {
        String::from_utf8_lossy(self.context.interner.get(t.sym)).into_owned()
    }

    /// `a ? b : c`, and the binary operators below it.
    fn conditional(&mut self, live: bool) -> Result<Value, String> {
        self.nest(|eval| eval.conditional_inner(live))
    }

    /// Runs `inner` one level deeper, or fails past [`MAX_NESTING`].
    fn nest(&mut self, inner: impl FnOnce(&mut Self) -> Result<Value, String>) -> Result<Value, String> {
        if self.depth >= MAX_NESTING {
            return Err(format!("expression nested deeper than {MAX_NESTING} levels"));
        }
        self.depth += 1;
        let value = inner(self);
        self.depth -= 1;
        value
    }

    fn conditional_inner(&mut self, live: bool) -> Result<Value, String> {
        let condition = self.binary(1, live)?;
        if self.peek().is_none_or(|t| t.kind != Kind::Question) {
            return Ok(condition);
        }
        self.pos += 1;
        let yes = self.conditional(live && condition.is_true())?;
        if self.peek().is_none_or(|t| t.kind != Kind::Colon) {
            return Err("'?' without following ':'".into());
        }
        self.pos += 1;
        let no = self.conditional(live && !condition.is_true())?;
        let unsigned = yes.unsigned || no.unsigned;
        let bits = if condition.is_true() { yes.bits } else { no.bits };
        Ok(Value { bits, unsigned })
    }

    fn binary(&mut self, min: u8, live: bool) -> Result<Value, String> {
        let mut left = self.unary(live)?;
        while let Some(op) = self.peek() {
            let Some(power) = precedence(op.kind) else { break };
            if power < min {
                break;
            }
            self.pos += 1;
            let right_live = match op.kind {
                Kind::AmpAmp => live && left.is_true(),
                Kind::PipePipe => live && !left.is_true(),
                _ => live,
            };
            let right =
                if op.kind == Kind::Question { unreachable!() } else { self.binary(power + 1, right_live)? };
            left = apply(op.kind, left, right, live)?;
        }
        Ok(left)
    }

    fn unary(&mut self, live: bool) -> Result<Value, String> {
        self.nest(|eval| eval.unary_inner(live))
    }

    fn unary_inner(&mut self, live: bool) -> Result<Value, String> {
        let Some(t) = self.peek() else {
            return Err("#if with no expression".into());
        };
        self.pos += 1;
        match t.kind {
            Kind::Plus => self.unary(live),
            Kind::Minus => {
                let v = self.unary(live)?;
                Ok(Value { bits: v.bits.wrapping_neg(), ..v })
            }
            Kind::Tilde => {
                let v = self.unary(live)?;
                Ok(Value { bits: !v.bits, ..v })
            }
            Kind::Bang => {
                let v = self.unary(live)?;
                Ok(Value::truth(!v.is_true()))
            }
            Kind::LParen => {
                let v = self.conditional(live)?;
                if self.peek().is_none_or(|t| t.kind != Kind::RParen) {
                    return Err("missing ')' in expression".into());
                }
                self.pos += 1;
                Ok(v)
            }
            Kind::Number => number(self.context.interner.get(t.sym)),
            Kind::Char => character(self.context.interner.get(t.sym), self.context.unsigned_char),
            Kind::Ident => Ok(Value::signed(match t.sym {
                sym::TRUE if self.context.c23 => 1,
                _ => 0,
            })),
            Kind::String => {
                Err(format!("token \"{}\" is not valid in preprocessor expressions", self.spelling(t)))
            }
            Kind::Hash => Err("assertion without predicate".into()),
            _ => Err(format!("token \"{}\" is not valid in preprocessor expressions", self.spelling(t))),
        }
    }
}

fn apply(op: Kind, a: Value, b: Value, live: bool) -> Result<Value, String> {
    let unsigned = a.unsigned || b.unsigned;
    let arith = |bits: u64| Value { bits, unsigned };
    Ok(match op {
        Kind::Comma => b,
        Kind::PipePipe => Value::truth(a.is_true() || b.is_true()),
        Kind::AmpAmp => Value::truth(a.is_true() && b.is_true()),
        Kind::Pipe => arith(a.bits | b.bits),
        Kind::Caret => arith(a.bits ^ b.bits),
        Kind::Amp => arith(a.bits & b.bits),
        Kind::EqEq => Value::truth(a.bits == b.bits),
        Kind::Ne => Value::truth(a.bits != b.bits),
        Kind::Lt | Kind::Gt | Kind::Le | Kind::Ge => {
            let ordering = if unsigned {
                a.bits.cmp(&b.bits)
            } else {
                (a.bits.cast_signed()).cmp(&b.bits.cast_signed())
            };
            Value::truth(match op {
                Kind::Lt => ordering.is_lt(),
                Kind::Gt => ordering.is_gt(),
                Kind::Le => ordering.is_le(),
                _ => ordering.is_ge(),
            })
        }
        Kind::Shl | Kind::Shr => {
            // A negative count shifts the other way, as in GCC.
            let negative = !b.unsigned && b.bits.cast_signed() < 0;
            let count = if negative { b.bits.wrapping_neg() } else { b.bits };
            let left = (op == Kind::Shl) != negative;
            let bits = if left {
                if count >= 64 { 0 } else { a.bits << count }
            } else if a.unsigned {
                if count >= 64 { 0 } else { a.bits >> count }
            } else {
                let v = a.bits.cast_signed();
                (if count >= 64 { v >> 63 } else { v >> count }).cast_unsigned()
            };
            Value { bits, unsigned: a.unsigned }
        }
        Kind::Plus => arith(a.bits.wrapping_add(b.bits)),
        Kind::Minus => arith(a.bits.wrapping_sub(b.bits)),
        Kind::Star => arith(a.bits.wrapping_mul(b.bits)),
        Kind::Slash | Kind::Percent => {
            if b.bits == 0 {
                if live {
                    return Err("division by zero in #if".into());
                }
                return Ok(arith(0));
            }
            let bits = if unsigned {
                if op == Kind::Slash { a.bits / b.bits } else { a.bits % b.bits }
            } else {
                let (x, y) = (a.bits.cast_signed(), b.bits.cast_signed());
                (if op == Kind::Slash { x.wrapping_div(y) } else { x.wrapping_rem(y) }).cast_unsigned()
            };
            arith(bits)
        }
        _ => unreachable!("not a binary operator"),
    })
}

/// An integer constant.
fn number(text: &[u8]) -> Result<Value, String> {
    let shown = || String::from_utf8_lossy(text).into_owned();
    let digits: Vec<u8> = text.iter().copied().filter(|&b| b != b'\'').collect();
    let (radix, body) = if digits.len() > 1 && digits[0] == b'0' && matches!(digits[1], b'x' | b'X') {
        (16, &digits[2..])
    } else if digits.len() > 1 && digits[0] == b'0' && matches!(digits[1], b'b' | b'B') {
        (2, &digits[2..])
    } else if digits[0] == b'0' {
        (8, &digits[..])
    } else {
        (10, &digits[..])
    };
    let end = body.iter().position(|&b| !(b as char).is_digit(radix)).unwrap_or(body.len());
    let (value_digits, suffix) = body.split_at(end);
    let floating = match radix {
        16 => suffix.iter().any(|&b| matches!(b, b'.' | b'p' | b'P')),
        10 | 8 => suffix.first().is_some_and(|&b| matches!(b, b'.' | b'e' | b'E')),
        _ => false,
    };
    if floating || radix == 8 && body.iter().any(|&b| matches!(b, b'.' | b'e' | b'E')) {
        return Err(format!("floating constant \"{}\" in preprocessor expression", shown()));
    }
    let suffix = suffix.to_ascii_lowercase();
    let unsigned_suffix = match suffix.as_slice() {
        b"" | b"l" | b"ll" | b"wb" => false,
        b"u" | b"ul" | b"lu" | b"ull" | b"llu" | b"uwb" | b"wbu" | b"z" | b"uz" | b"zu" => true,
        _ => {
            return Err(format!(
                "invalid suffix \"{}\" on integer constant",
                String::from_utf8_lossy(&suffix)
            ));
        }
    };
    if value_digits.is_empty() && radix != 8 {
        return Err(format!("invalid integer constant \"{}\"", shown()));
    }
    let mut bits: u64 = 0;
    for &d in value_digits {
        let digit = u64::from((d as char).to_digit(radix).unwrap_or(0));
        bits = bits
            .checked_mul(u64::from(radix))
            .and_then(|v| v.checked_add(digit))
            .ok_or_else(|| format!("integer constant \"{}\" is too large", shown()))?;
    }
    // A constant too large for intmax_t is unsigned.
    Ok(Value { bits, unsigned: unsigned_suffix || bits > i64::MAX as u64 })
}

#[allow(clippy::many_single_char_names, reason = "the usual names of escape-sequence parsing")]
/// A character constant, as GCC evaluates it on a target with 8-bit `char` and 32-bit
/// `int` and `wchar_t`.
fn character(text: &[u8], unsigned_char: bool) -> Result<Value, String> {
    let quote = text.iter().position(|&b| b == b'\'').unwrap_or(0);
    let prefix = &text[..quote];
    let body = &text[quote + 1..text.len().saturating_sub(1).max(quote + 1)];
    let wide = !prefix.is_empty() && prefix != b"u8";
    let mut units: Vec<u32> = Vec::new();
    let mut i = 0;
    while i < body.len() {
        let c = body[i];
        if c != b'\\' {
            if wide && c >= 0x80 {
                // A UTF-8 sequence is one character of a wide constant.
                let len = match c {
                    0xc0..=0xdf => 2,
                    0xe0..=0xef => 3,
                    _ => 4,
                };
                let s = std::str::from_utf8(&body[i..(i + len).min(body.len())]).ok();
                units.push(s.and_then(|s| s.chars().next()).map_or(u32::from(c), u32::from));
                i += len;
            } else {
                units.push(u32::from(c));
                i += 1;
            }
            continue;
        }
        i += 1;
        let Some(&e) = body.get(i) else { break };
        i += 1;
        let value = match e {
            b'n' => 10,
            b't' => 9,
            b'r' => 13,
            b'a' => 7,
            b'b' => 8,
            b'f' => 12,
            b'v' => 11,
            b'e' | b'E' => 27,
            b'0'..=b'7' => {
                let mut v = u32::from(e - b'0');
                let mut n = 1;
                while n < 3 && i < body.len() && (b'0'..=b'7').contains(&body[i]) {
                    v = v * 8 + u32::from(body[i] - b'0');
                    i += 1;
                    n += 1;
                }
                v
            }
            b'x' => {
                let mut v: u32 = 0;
                while i < body.len() && body[i].is_ascii_hexdigit() {
                    v = v.wrapping_mul(16).wrapping_add((body[i] as char).to_digit(16).unwrap_or(0));
                    i += 1;
                }
                v
            }
            b'u' | b'U' => {
                let n = if e == b'u' { 4 } else { 8 };
                let hex = std::str::from_utf8(&body[i..(i + n).min(body.len())]).unwrap_or("0");
                i += n;
                let code = u32::from_str_radix(hex, 16).unwrap_or(0);
                if wide {
                    code
                } else {
                    let mut buf = [0u8; 4];
                    let s = char::from_u32(code).unwrap_or('\u{fffd}').encode_utf8(&mut buf);
                    let bytes = s.as_bytes();
                    for &b in &bytes[..bytes.len() - 1] {
                        units.push(u32::from(b));
                    }
                    u32::from(bytes[bytes.len() - 1])
                }
            }
            other => u32::from(other),
        };
        units.push(value);
    }
    if units.is_empty() {
        return Err("empty character constant".into());
    }
    let value = match prefix {
        b"" => {
            if units.len() == 1 {
                let c = units[0].to_le_bytes()[0];
                if unsigned_char { i64::from(c) } else { i64::from(c.cast_signed()) }
            } else {
                // Multi-character constants are ints, with each character in 8 bits.
                let mut v: u32 = 0;
                for &u in units.iter().rev().take(4).rev() {
                    v = (v << 8) | (u & 0xff);
                }
                i64::from(v.cast_signed())
            }
        }
        b"u8" => i64::from(units[units.len() - 1] & 0xff),
        b"u" => i64::from(units[units.len() - 1] & 0xffff),
        b"U" => {
            return Ok(Value { bits: u64::from(units[units.len() - 1]), unsigned: false });
        }
        _ => i64::from(units[units.len() - 1].cast_signed()),
    };
    Ok(Value::signed(value))
}
