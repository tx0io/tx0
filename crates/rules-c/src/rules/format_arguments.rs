use tx0_c::kind::{CALL_EXPR, NAME_REF};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, known_function, library_function};
use crate::scope::{Scopes, Target};
use crate::syntax::{Call, literal_string};

/// `printf("%s: %d\n", name)`: the format asks for two arguments and gets one, so `printf`
/// reads whatever happens to be where the second would be, which is undefined behavior. An
/// argument the format never uses is ignored, which is as likely a mistake.
///
/// Checked are `printf`, `fprintf`, `dprintf`, `sprintf` and `snprintf` of the C library,
/// which the file neither declares nor defines as a macro, with a format written as string
/// literals only. A format with a conversion outside the C standard and POSIX, such as the
/// extensions of the Linux kernel's `printk`, with positional arguments such as `%1$s`, or
/// with a macro in it, as in `"%" PRIu64`, is not counted. `%m` of the GNU C library takes
/// no argument. Too few arguments are reported only if none of them may be a macro that
/// stands for several, as a name not declared in the file or a call of one may be.
pub(crate) struct FormatArguments(RuleInfo);

impl FormatArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "format-arguments",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a format string of `printf` and its arguments do not match",
        ))
    }
}

impl Default for FormatArguments {
    fn default() -> Self {
        Self::new()
    }
}

/// The functions checked and the position of their format.
const FUNCTIONS: [(&str, usize); 5] =
    [("printf", 0), ("fprintf", 1), ("dprintf", 1), ("sprintf", 1), ("snprintf", 2)];

impl Rule for FormatArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(tx0_c::kind::CALL_EXPR).filter_map(Call::of) {
            let Some(&(name, position)) = FUNCTIONS.iter().find(|(n, _)| call.name() == n.as_bytes()) else {
                continue;
            };
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let Some(format) = args.get(position).copied() else { continue };
            let Some(text) = literal_string(format).and_then(|t| unescape(&t)) else { continue };
            let Some(needed) = conversions(&text) else { continue };
            if !as_written(&scopes, call.node) {
                continue;
            }
            let given = args.len() - position - 1;
            // A macro among the arguments may stand for several of them.
            if needed > given && args[position + 1..].iter().any(|a| may_be_several(&scopes, *a)) {
                continue;
            }
            let plural = |n: usize| if n == 1 { "argument" } else { "arguments" };
            if needed > given {
                cx.report(
                    call.node,
                    format!("the format asks for {needed} {} but `{name}` gets {given}", plural(needed)),
                )
                .label(format, "the format")
                .note(
                    "the missing arguments are read from wherever they would be, which is undefined behavior",
                )
                .emit();
            } else if needed < given {
                cx.report(
                    call.node,
                    format!("the format uses {needed} {} but `{name}` gets {given}", plural(needed)),
                )
                .label(format, "the format")
                .note("arguments the format does not use are ignored")
                .emit();
            }
        }
    }
}

/// Whether an argument may be a macro that stands for several arguments, as
/// `LSN_FORMAT_ARGS(lsn)` does for `%X/%X`: a name that is not a variable or enumerator of
/// the file, or a call of something that is not a known function.
fn may_be_several(scopes: &Scopes<'_>, arg: SyntaxNode<'_>) -> bool {
    match arg.kind() {
        k if k == NAME_REF => !matches!(scopes.resolve(arg), Target::Decl(_)),
        k if k == CALL_EXPR => Call::of(arg).is_none_or(|c| !known_function(scopes, c.name())),
        _ => false,
    }
}

/// The text of a string literal's contents with its escapes replaced. `None` for escapes
/// that are not plain C.
fn unescape(text: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let b = text[i];
        if b != b'\\' {
            out.push(b);
            i += 1;
            continue;
        }
        let next = *text.get(i + 1)?;
        i += 2;
        match next {
            b'n' | b't' | b'r' | b'a' | b'b' | b'f' | b'v' | b'e' | b'\\' | b'\'' | b'"' | b'?' => {
                // Only `%` matters below; any other byte stands in for these.
                out.push(if next == b'\\' { b'\\' } else { b' ' });
            }
            b'x' => {
                let start = i;
                while i < text.len() && text[i].is_ascii_hexdigit() {
                    i += 1;
                }
                let digits = std::str::from_utf8(&text[start..i]).ok()?;
                out.push(u8::try_from(u32::from_str_radix(digits, 16).ok()?).ok()?);
            }
            b'0'..=b'7' => {
                let start = i - 1;
                while i < text.len() && i < start + 3 && (b'0'..=b'7').contains(&text[i]) {
                    i += 1;
                }
                let digits = std::str::from_utf8(&text[start..i]).ok()?;
                out.push(u8::try_from(u32::from_str_radix(digits, 8).ok()?).ok()?);
            }
            _ => return None,
        }
    }
    Some(out)
}

/// The number of arguments a format takes. `None` for anything outside the conversions of
/// the C standard and POSIX, and for positional arguments.
fn conversions(format: &[u8]) -> Option<usize> {
    let mut count = 0;
    let mut i = 0;
    while i < format.len() {
        if format[i] != b'%' {
            i += 1;
            continue;
        }
        i += 1;
        if format.get(i) == Some(&b'%') {
            i += 1;
            continue;
        }
        let start = i;
        while matches!(format.get(i), Some(b'-' | b'+' | b' ' | b'#' | b'0' | b'\'')) {
            i += 1;
        }
        // Width.
        if format.get(i) == Some(&b'*') {
            count += 1;
            i += 1;
        } else {
            let start = i;
            while format.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
            if i > start && format.get(i) == Some(&b'$') {
                return None;
            }
        }
        // Precision.
        if format.get(i) == Some(&b'.') {
            i += 1;
            if format.get(i) == Some(&b'*') {
                count += 1;
                i += 1;
            } else {
                while format.get(i).is_some_and(u8::is_ascii_digit) {
                    i += 1;
                }
            }
        }
        // Length.
        for length in [&b"hh"[..], b"ll", b"h", b"l", b"j", b"z", b"t", b"L"] {
            if format[i..].starts_with(length) {
                i += length.len();
                break;
            }
        }
        match format.get(i)? {
            b'd' | b'i' | b'o' | b'u' | b'x' | b'X' | b'f' | b'F' | b'e' | b'E' | b'g' | b'G' | b'a'
            | b'A' | b'c' | b's' | b'p' | b'n' => count += 1,
            // `%m` takes nothing, and nothing goes between `%` and `m`.
            b'm' if i == start => {}
            _ => return None,
        }
        // `%p` followed by a letter is one of the kernel's extensions, as `%pS`.
        if format[i] == b'p' && format.get(i + 1).is_some_and(u8::is_ascii_alphanumeric) {
            return None;
        }
        i += 1;
    }
    Some(count)
}

#[cfg(test)]
mod tests {
    use super::{conversions, unescape};

    #[test]
    fn counts() {
        assert_eq!(conversions(b"%d %s\n"), Some(2));
        assert_eq!(conversions(b"100%%"), Some(0));
        assert_eq!(conversions(b"%*.*f"), Some(3));
        assert_eq!(conversions(b"%-08lld|%zu|%hhx"), Some(3));
        assert_eq!(conversions(b"%m"), Some(0));
        assert_eq!(conversions(b"%lm"), None);
        assert_eq!(conversions(b"%1$s"), None);
        assert_eq!(conversions(b"%pS"), None);
        assert_eq!(conversions(b"%p\n"), Some(1));
        assert_eq!(conversions(b"%k"), None);
        assert_eq!(conversions(b"%"), None);
        assert_eq!(conversions(b"%I64d"), None);
    }

    #[test]
    fn escapes() {
        assert_eq!(unescape(b"\\x25s"), Some(b"%s".to_vec()));
        assert_eq!(unescape(b"\\045s\\n"), Some(b"%s ".to_vec()));
        assert_eq!(unescape(b"\\q"), None);
    }
}
