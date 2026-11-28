use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::literal_string;

/// `scanf("%s", buf)`: `%s` and `%[` without a width read as many characters as the input
/// holds, so a long word overwrites whatever follows the buffer. A width one less than the
/// buffer, as `%63s`, stops in time.
///
/// The format must be a string literal; `%*s`, which reads without storing, and the
/// allocating `%ms` are left alone. `sscanf`, whose input often has a known length, is
/// left to `sscanf-unbounded-string`.
pub(crate) struct ScanfUnboundedString(RuleInfo);

impl ScanfUnboundedString {
    pub(crate) fn new() -> Self {
        Self(info(
            "scanf-unbounded-string",
            Tier::Default,
            Level::Warning,
            &["bug", "security", "cwe-120"],
            "`scanf` reads a string into a buffer with no limit on its length",
        ))
    }
}

impl Default for ScanfUnboundedString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ScanfUnboundedString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["scanf", "fscanf"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"scanf", b"fscanf"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let index = usize::from(call.name() != b"scanf");
            let Some(format) = args.get(index).copied() else { continue };
            let Some(text) = literal_string(format) else { continue };
            let Some(conversion) = unbounded(&text) else { continue };
            if !as_written(&scopes, call.node) {
                continue;
            }
            let name = String::from_utf8_lossy(call.name()).into_owned();
            cx.report(format, format!("`{conversion}` lets `{name}` write any number of characters"))
                .note("give the conversion a width one less than the size of the buffer")
                .emit();
        }
    }
}

/// The first conversion of a format that stores a string without a width.
pub(crate) fn unbounded(format: &[u8]) -> Option<String> {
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
        let suppressed = format.get(i) == Some(&b'*');
        if suppressed {
            i += 1;
        }
        let width_start = i;
        while format.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        let width = i > width_start;
        let mut allocating = false;
        while let Some(&c) = format.get(i) {
            if c == b'm' || c == b'a' && format.get(i + 1).is_some_and(|n| *n == b's' || *n == b'[') {
                allocating = true;
            } else if !b"hlLjztq".contains(&c) {
                break;
            }
            i += 1;
        }
        let conversion = *format.get(i)?;
        if (conversion == b's' || conversion == b'[') && !width && !suppressed && !allocating {
            return Some(if conversion == b's' { "%s".to_owned() } else { "%[".to_owned() });
        }
        if conversion == b'[' {
            i += 1;
            if format.get(i) == Some(&b'^') {
                i += 1;
            }
            if format.get(i) == Some(&b']') {
                i += 1;
            }
            while format.get(i).is_some_and(|c| *c != b']') {
                i += 1;
            }
        }
        i += 1;
    }
    None
}
