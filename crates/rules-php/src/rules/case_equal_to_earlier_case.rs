use tx0_php::kind::{CASE_CLAUSE, CASE_KW, FALSE_KW, FLOAT, LITERAL, NULL_KW, SWITCH_BODY, TRUE_KW};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{int_value, literal_keyword, same_tokens_any_case, snippet, string_value, unparen};

rule! {
    /// `switch` compares with `==`, so `case '1':` after `case 1:`, `case '1.0':` after
    /// `case '1':`, or `case null:` after `case false:` can never be reached: PHP finds the
    /// value equal to the earlier case and takes that branch. Numeric strings compare as
    /// numbers, and `true`, `false` and `null` compare as booleans with everything else.
    /// Use `match`, which compares with `===`, or give each case a distinct value.
    ///
    /// Reported is a `case` with a literal that is written differently from an earlier
    /// literal `case` of the same `switch` but equal to it under the comparison rules of
    /// PHP 8. Cases written the same are left to `duplicate-case`.
    CaseEqualToEarlierCase,
    "case-equal-to-earlier-case",
    Recommended,
    Warning,
    ["bug"],
    "a case of a switch is loosely equal to an earlier case, so it can never be reached",
}

/// A literal value, as PHP compares it.
#[derive(Clone, Debug, PartialEq)]
enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
}

/// The number a numeric string stands for, as PHP 8 reads it: white space around it, a
/// sign, digits with a decimal point and an exponent. Leading-numeric strings such as
/// `'1a'` are not numeric.
fn numeric(text: &str) -> Option<f64> {
    let trimmed = text.trim_matches([' ', '\t', '\n', '\r', '\u{b}', '\u{c}']);
    let body = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(i) => (&body[..i], Some(&body[i + 1..])),
        None => (body, None),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() && fraction.is_empty() || !digits(whole) || !digits(fraction) {
        return None;
    }
    if let Some(exponent) = exponent {
        let exponent = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
        if exponent.is_empty() || !digits(exponent) {
            return None;
        }
    }
    trimmed.parse().ok()
}

impl Value {
    fn of(node: SyntaxNode<'_>) -> Option<Self> {
        match literal_keyword(node) {
            Some(TRUE_KW) => return Some(Self::Bool(true)),
            Some(FALSE_KW) => return Some(Self::Bool(false)),
            Some(NULL_KW) => return Some(Self::Null),
            _ => {}
        }
        if let Some(i) = int_value(node) {
            return Some(Self::Int(i));
        }
        let inner = unparen(node);
        if inner.kind() == LITERAL && inner.first_token().is_some_and(|t| t.kind() == FLOAT) {
            let text: String = String::from_utf8_lossy(inner.text()).chars().filter(|&c| c != '_').collect();
            return text.parse().ok().map(Self::Float);
        }
        let text = string_value(node)?;
        // Escapes that `string_value` keeps as written, such as `\x31`, would change the value.
        (!text.contains('\\')).then_some(Self::Str(text))
    }

    fn truthy(&self) -> bool {
        match self {
            Self::Null => false,
            Self::Bool(b) => *b,
            Self::Int(i) => *i != 0,
            Self::Float(f) => *f != 0.0,
            Self::Str(s) => !s.is_empty() && s != "0",
        }
    }

    fn number(&self) -> Option<f64> {
        match self {
            #[allow(clippy::cast_precision_loss, reason = "PHP converts the integer the same way")]
            Self::Int(i) => Some(*i as f64),
            Self::Float(f) => Some(*f),
            _ => None,
        }
    }

    /// Whether `==` holds between two values in PHP 8.
    #[allow(clippy::float_cmp, reason = "PHP compares the numbers exactly")]
    fn loosely_equal(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Bool(_), _) | (_, Self::Bool(_)) => self.truthy() == other.truthy(),
            (Self::Null, Self::Null) => true,
            (Self::Null, Self::Str(s)) | (Self::Str(s), Self::Null) => s.is_empty(),
            (Self::Null, number) | (number, Self::Null) => !number.truthy(),
            (Self::Str(a), Self::Str(b)) => match (numeric(a), numeric(b)) {
                (Some(x), Some(y)) => x == y,
                _ => a == b,
            },
            (Self::Str(s), number) | (number, Self::Str(s)) => {
                let n = number.number().unwrap_or(f64::NAN);
                match numeric(s) {
                    Some(x) => x == n,
                    // A number against a non-numeric string compares as strings.
                    None => match number {
                        Self::Int(i) => i.to_string() == *s,
                        _ => false,
                    },
                }
            }
            (a, b) => a.number() == b.number(),
        }
    }
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("case") {
        return;
    }
    let mut found = Vec::new();
    for body in cx.nodes_of(SWITCH_BODY) {
        let mut earlier: Vec<(SyntaxNode<'_>, Value)> = Vec::new();
        for label in body
            .children()
            .filter(|c| c.kind() == CASE_CLAUSE && c.first_token().is_some_and(|t| t.kind() == CASE_KW))
            .filter_map(SyntaxNode::first_child)
        {
            let Some(value) = Value::of(label) else { continue };
            let hit = earlier
                .iter()
                .find(|(node, v)| !same_tokens_any_case(*node, label) && v.loosely_equal(&value));
            if let Some((first, _)) = hit {
                found.push((label, *first));
            } else {
                earlier.push((label, value));
            }
        }
    }
    for (label, first) in found {
        cx.report(
            label,
            format!("`{}` equals the earlier case `{}` under `==`", snippet(label), snippet(first)),
        )
        .label(first, "this case takes the value first")
        .note("switch compares loosely; `match` compares with `===`")
        .emit();
    }
}

#[cfg(test)]
mod tests {
    use super::{Value, numeric};

    #[test]
    fn compares_like_php_8() {
        let s = |t: &str| Value::Str(t.to_owned());
        assert!(Value::Int(1).loosely_equal(&s("1")));
        assert!(Value::Int(1).loosely_equal(&s(" 1 ")));
        assert!(s("1").loosely_equal(&s("01")));
        assert!(s("1e3").loosely_equal(&s("1000")));
        assert!(s("10").loosely_equal(&Value::Float(10.0)));
        assert!(Value::Null.loosely_equal(&Value::Bool(false)));
        assert!(Value::Null.loosely_equal(&s("")));
        assert!(Value::Null.loosely_equal(&Value::Int(0)));
        assert!(Value::Bool(true).loosely_equal(&s("yes")));
        assert!(Value::Bool(false).loosely_equal(&s("0")));
        assert!(!Value::Int(0).loosely_equal(&s("a")));
        assert!(!Value::Int(0).loosely_equal(&s("")));
        assert!(!Value::Null.loosely_equal(&s("0")));
        assert!(!s("abc").loosely_equal(&s("ABC")));
        assert!(!s("1a").loosely_equal(&s("1")));
        assert!(!s("0x1A").loosely_equal(&s("26")));
        assert_eq!(numeric("."), None);
        assert_eq!(numeric("1."), Some(1.0));
        assert_eq!(numeric(".5"), Some(0.5));
        assert_eq!(numeric("1e"), None);
        assert_eq!(numeric(""), None);
    }
}
