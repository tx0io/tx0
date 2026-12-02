use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{FIELD_ACCESS, LITERAL, METHOD_CALL, NAME_REF, STRING_LITERAL};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, recovered, unparen};
use crate::types::{STRING, Type, names_class, type_of};

/// `String.format("%s: %d", name)` throws `MissingFormatArgumentException`: the format
/// asks for two arguments and gets one. An argument the format never uses is dropped
/// without a word, which is as likely a mistake. A conversion that does not exist, such as
/// `%i`, throws too.
///
/// Checked are `String.format`, `formatted` on a string and `printf` and `format` on
/// `System.out` and `System.err`, with a string literal as the format. A single argument
/// whose type is an array, or not known, may be the array of all arguments, and its count
/// is not compared.
pub(crate) struct FormatArguments(RuleInfo);

impl FormatArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "format-arguments",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a format string and its arguments do not match",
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
        Triggers::nodes(&[METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(expr) else { continue };
            let Some((format, args)) = format_call(&scopes, call) else { continue };
            let Some(text) = string_value(format.first_token().map_or(&b""[..], |t| t.text())) else {
                continue;
            };
            if recovered(expr) {
                continue;
            }
            let needed = match parse(&text) {
                Ok(needed) => needed,
                Err(problem) => {
                    cx.report(format, problem).note("the call throws when it runs").emit();
                    continue;
                }
            };
            let given = args.len();
            if given == 1 && type_of(&scopes, args[0]).is_none_or(|t| t == Type::Array || t == Type::Null) {
                continue;
            }
            let plural = |n: usize| if n == 1 { "argument" } else { "arguments" };
            if needed > given {
                cx.report(expr, format!("the format asks for {needed} {} but gets {given}", plural(needed)))
                    .label(format, "the format")
                    .note("the call throws `MissingFormatArgumentException`")
                    .emit();
            } else if needed < given {
                cx.report(expr, format!("the format uses {needed} {} but gets {given}", plural(needed)))
                    .label(format, "the format")
                    .note("arguments the format does not use are ignored")
                    .emit();
            }
        }
    }
}

/// The format literal and the arguments of a formatting call.
pub(crate) fn format_call<'a>(
    scopes: &Scopes<'_>,
    call: Call<'a>,
) -> Option<(SyntaxNode<'a>, Vec<SyntaxNode<'a>>)> {
    let receiver = call.receiver?;
    let args: Vec<SyntaxNode<'a>> = call.arguments().collect();
    let is_literal = |n: SyntaxNode<'_>| {
        let n = unparen(n);
        n.kind() == LITERAL && n.first_token().is_some_and(|t| t.kind() == STRING_LITERAL)
    };
    if call.named("formatted") {
        let receiver = unparen(receiver);
        return (is_literal(receiver) && type_of(scopes, receiver) == Some(STRING))
            .then_some((receiver, args));
    }
    let console = call.named("printf") || call.named("format");
    let stream = receiver.kind() == FIELD_ACCESS
        && receiver.last_token().is_some_and(|t| t.text() == b"out" || t.text() == b"err")
        && receiver.first_child().is_some_and(|s| names_class(scopes, s, "java.lang.System"));
    let string = call.named("format") && names_class(scopes, receiver, "java.lang.String");
    if !(console && stream || string) {
        return None;
    }
    // A locale may come first: a `Locale` constant.
    let skip = match args.first() {
        Some(first) if is_literal(*first) => 0,
        Some(first) if is_locale(*first) && args.get(1).is_some_and(|a| is_literal(*a)) => 1,
        _ => return None,
    };
    let format = unparen(args[skip]);
    Some((format, args[skip + 1..].to_vec()))
}

/// Whether an expression is a constant of `Locale`, as `Locale.ROOT`.
fn is_locale(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == FIELD_ACCESS
        && expr.first_child().is_some_and(|c| c.kind() == NAME_REF && c.text() == b"Locale")
        && expr.last_token().is_some_and(|t| t.text().iter().all(|b| b.is_ascii_uppercase() || *b == b'_'))
}

/// The value of a string literal, with escapes decoded. `None` if it cannot be read.
pub(crate) fn string_value(text: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(text).ok()?;
    let inner = text.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::new();
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'b' => out.push('\u{8}'),
            'r' => out.push('\r'),
            'f' => out.push('\u{c}'),
            's' => out.push(' '),
            'u' => {
                while chars.peek() == Some(&'u') {
                    chars.next();
                }
                let hex: String = (0..4).filter_map(|_| chars.next()).collect();
                out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
            }
            d @ '0'..='7' => {
                let mut value = d.to_digit(8)?;
                let max = if d <= '3' { 2 } else { 1 };
                for _ in 0..max {
                    match chars.peek().and_then(|c| c.to_digit(8)) {
                        Some(v) => {
                            value = value * 8 + v;
                            chars.next();
                        }
                        None => break,
                    }
                }
                out.push(char::from_u32(value)?);
            }
            other => out.push(other),
        }
    }
    Some(out)
}

/// The number of arguments a format uses, or what is wrong with it.
pub(crate) fn parse(format: &str) -> Result<usize, String> {
    Ok(specifiers(format)?.iter().map(|s| s.0).max().unwrap_or(0))
}

/// The specifiers of a format that take an argument: the argument's number, from 1, and
/// the conversion, as `(1, b'd')`; or what is wrong with the format.
pub(crate) fn specifiers(format: &str) -> Result<Vec<(usize, u8)>, String> {
    let bytes = format.as_bytes();
    let mut i = 0;
    let mut ordinary = 0;
    let mut out = Vec::new();
    let mut previous: Option<usize> = None;
    while i < bytes.len() {
        if bytes[i] != b'%' {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        // %[index$][flags][width][.precision]conversion
        let digits_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        let mut index = None;
        if i < bytes.len() && bytes[i] == b'$' && i > digits_start {
            match format[digits_start..i].parse::<u32>() {
                Ok(n) if (1..=i32::MAX as u32).contains(&n) => index = Some(n as usize),
                _ => return Err(format!("`{}` is not a valid argument index", &format[start..=i])),
            }
            i += 1;
        } else {
            i = digits_start;
        }
        let mut relative = false;
        while i < bytes.len() && b"-#+ 0,(<".contains(&bytes[i]) {
            relative |= bytes[i] == b'<';
            i += 1;
        }
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'.' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
        }
        let Some(&conversion) = bytes.get(i) else {
            return Err(format!("the format ends in an incomplete specifier `{}`", &format[start..]));
        };
        i += 1;
        let takes = match conversion {
            b'%' | b'n' => false,
            b'b' | b'B' | b'h' | b'H' | b's' | b'S' | b'c' | b'C' | b'd' | b'o' | b'x' | b'X' | b'e'
            | b'E' | b'f' | b'g' | b'G' | b'a' | b'A' => true,
            b't' | b'T' => {
                let Some(&suffix) = bytes.get(i) else {
                    return Err("the format ends in an incomplete date specifier".to_owned());
                };
                if !b"HIklMSLNpzZsQBbhAaCYyjmdeRTrDFc".contains(&suffix) {
                    let spec = through_char_at(format, start, i);
                    return Err(format!("`{spec}` is not a date conversion"));
                }
                i += 1;
                true
            }
            _ => {
                let spec = through_char_at(format, start, i - 1);
                return Err(format!("`{spec}` is not a format conversion"));
            }
        };
        if !takes {
            continue;
        }
        let used = if relative {
            match previous {
                Some(p) => p,
                None => return Err("`%<` refers to an argument before the first".to_owned()),
            }
        } else if let Some(index) = index {
            index
        } else {
            ordinary += 1;
            ordinary
        };
        previous = Some(used);
        out.push((used, conversion));
    }
    Ok(out)
}

/// The text from `start` through the whole character that begins at byte `at`, which may
/// take several bytes.
fn through_char_at(format: &str, start: usize, at: usize) -> &str {
    let end = at + format[at..].chars().next().map_or(0, char::len_utf8);
    &format[start..end]
}
