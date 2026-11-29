use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    BINARY_EXPR, DICT_ENTRY, DICT_EXPR, LIST_EXPR, LITERAL, PERCENT, SET_EXPR, STARRED_EXPR, STRING_LIT,
    TUPLE_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{string_value, unparen};

/// `"%s and %s" % (a,)`: formatting with `%` raises an exception when a constant format
/// and the values written next to it do not fit together. The values are known when they
/// are a tuple display, a dict display or a single literal; a name or a call could hold a
/// tuple of any length, so then only the format itself is checked.
///
/// Reported are conversions Python does not know, a `%` at the end of the format, a tuple
/// whose length differs from the number of conversions, a single value for a format that
/// needs another number, a tuple or literal for a format that names its values, and names
/// missing from a dict display. Formats that mix named and unnamed conversions are left
/// alone, since a dict can then also be a value.
pub(crate) struct FormatArguments(RuleInfo);

impl FormatArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "format-arguments",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `%` format and its values do not match",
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            if expr.child_token(PERCENT).is_none() {
                continue;
            }
            let mut operands = expr.children();
            let (Some(format), Some(values)) = (operands.next(), operands.next()) else { continue };
            let format = unparen(format);
            let Some(value) = string_value(format).filter(|_| format.kind() == STRING_LIT) else { continue };
            if let Some(message) = problem(&value.value, value.bytes, unparen(values)) {
                cx.report(expr, message).emit();
            }
        }
    }
}

/// What is wrong with formatting `values` with `format`, if anything.
fn problem(format: &[u8], bytes: bool, values: SyntaxNode<'_>) -> Option<String> {
    let conversions = match parse(format, bytes) {
        Ok(conversions) => conversions,
        Err(Malformed::Unsupported(c)) => {
            return Some(format!(
                "the format has a conversion `%{}` that Python does not know",
                char::from(c)
            ));
        }
        Err(Malformed::Incomplete) => return Some("the format ends with a single `%`".to_owned()),
    };
    let named = conversions.iter().filter(|c| c.key.is_some()).count();
    let kind = values.kind();
    if named == 0 {
        let needed: usize = conversions.iter().map(|c| 1 + c.stars).sum();
        let given = if kind == TUPLE_EXPR {
            if values.children().any(|n| n.kind() == STARRED_EXPR) {
                return None;
            }
            values.children().count()
        } else if kind == DICT_EXPR {
            // A dict is one value, and with no conversions it is not reported as extra.
            return (needed > 1).then(|| format!("the format needs {needed} values, but 1 dict is given"));
        } else if [LITERAL, STRING_LIT, LIST_EXPR, SET_EXPR].contains(&kind) {
            1
        } else {
            return None;
        };
        return (needed != given).then(|| mismatch(needed, given));
    }
    if named < conversions.len() || conversions.iter().any(|c| c.stars > 0) {
        return None;
    }
    if [TUPLE_EXPR, LITERAL, STRING_LIT, LIST_EXPR, SET_EXPR].contains(&kind) {
        return Some("the format names its values, so it needs a mapping".to_owned());
    }
    if kind != DICT_EXPR {
        return None;
    }
    let mut keys = Vec::new();
    for entry in values.children() {
        let key = (entry.kind() == DICT_ENTRY).then(|| entry.first_child()).flatten();
        match key.map(unparen).and_then(string_value) {
            Some(key) if !key.bytes => keys.push(key.value),
            _ => return None,
        }
    }
    let missing =
        conversions.iter().filter_map(|c| c.key.as_deref()).find(|k| !keys.iter().any(|key| key == k))?;
    Some(format!(
        "the format uses the key `{}`, which the dict does not have",
        String::from_utf8_lossy(missing)
    ))
}

fn mismatch(needed: usize, given: usize) -> String {
    let given = match given {
        0 => "none are".to_owned(),
        1 => "1 is".to_owned(),
        n => format!("{n} are"),
    };
    match needed {
        0 => format!("the format has no conversions, but {given} given"),
        1 => format!("the format needs 1 value, but {given} given"),
        n => format!("the format needs {n} values, but {given} given"),
    }
}

/// A conversion of a `%` format, other than `%%`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Conversion {
    /// The name in `%(name)s`.
    pub(crate) key: Option<Vec<u8>>,
    /// How many values the width and precision take, written as `*`.
    pub(crate) stars: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Malformed {
    Unsupported(u8),
    Incomplete,
}

/// The conversions of a format, as `printf`-style formatting reads them.
pub(crate) fn parse(format: &[u8], bytes: bool) -> Result<Vec<Conversion>, Malformed> {
    let mut conversions = Vec::new();
    let mut rest = format;
    while let Some(at) = rest.iter().position(|&b| b == b'%') {
        rest = &rest[at + 1..];
        let spec_start = rest.len();
        let mut key = None;
        if rest.first() == Some(&b'(') {
            // Parentheses inside a key nest.
            let mut depth = 0;
            let end = rest.iter().position(|&b| {
                depth += i32::from(b == b'(') - i32::from(b == b')');
                depth == 0
            });
            let end = end.ok_or(Malformed::Incomplete)?;
            key = Some(rest[1..end].to_vec());
            rest = &rest[end + 1..];
        }
        let mut stars = 0;
        let flags = rest.iter().take_while(|b| b"#0- +".contains(b)).count();
        rest = &rest[flags..];
        for part in 0..2 {
            if part == 1 {
                match rest.first() {
                    Some(b'.') => rest = &rest[1..],
                    _ => break,
                }
            }
            if rest.first() == Some(&b'*') {
                stars += 1;
                rest = &rest[1..];
            } else {
                rest = &rest[rest.iter().take_while(|b| b.is_ascii_digit()).count()..];
            }
        }
        rest = &rest[rest.iter().take_while(|b| b"hlL".contains(b)).count()..];
        let bare = rest.len() == spec_start;
        let (&conversion, tail) = rest.split_first().ok_or(Malformed::Incomplete)?;
        rest = tail;
        match conversion {
            b'%' if bare => {}
            b'd' | b'i' | b'o' | b'u' | b'x' | b'X' | b'e' | b'E' | b'f' | b'F' | b'g' | b'G' | b'c'
            | b'r' | b's' | b'a' => conversions.push(Conversion { key, stars }),
            b'b' if bytes => conversions.push(Conversion { key, stars }),
            other => return Err(Malformed::Unsupported(other)),
        }
    }
    Ok(conversions)
}

#[cfg(test)]
mod tests {
    use super::{Conversion, Malformed, parse};

    fn plain(stars: usize) -> Conversion {
        Conversion { key: None, stars }
    }

    #[test]
    fn formats() {
        assert_eq!(parse(b"100%% of %s and %-5.2f%%", false), Ok(vec![plain(0), plain(0)]));
        assert_eq!(parse(b"%*d %.*f %*.*s", false), Ok(vec![plain(1), plain(1), plain(2)]));
        assert_eq!(parse(b"%(a)s %(b(c))#x", false).map(|c| c.len()), Ok(2));
        assert_eq!(parse(b"%ld %hi %Lf", false).map(|c| c.len()), Ok(3));
        assert_eq!(parse(b"%b", true).map(|c| c.len()), Ok(1));
        assert_eq!(parse(b"%b", false), Err(Malformed::Unsupported(b'b')));
        assert_eq!(parse(b"%y", false), Err(Malformed::Unsupported(b'y')));
        assert_eq!(parse(b"50 %", false), Err(Malformed::Incomplete));
        assert_eq!(parse(b"%5%", false), Err(Malformed::Unsupported(b'%')));
        assert_eq!(parse(b"%(name", false), Err(Malformed::Incomplete));
    }
}
