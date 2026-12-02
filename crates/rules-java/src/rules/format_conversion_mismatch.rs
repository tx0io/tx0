use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::METHOD_CALL;
use tx0_rule::{Context, Rule, Triggers};

use super::format_arguments::{format_call, specifiers, string_value};
use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, recovered};
use crate::types::{STRING, Type, type_of};

/// `String.format("%d items", count)` with a `String` count, or `"%.2f"` with an `int`,
/// throws `IllegalFormatConversionException` when it runs: `%d`, `%o` and `%x` take only
/// integers, `%f`, `%e`, `%g` and `%a` only floating-point numbers, `%c` a character or a
/// code point and `%t` a date or a time. Java does not convert between them, an `int` is
/// not printed as `1.00`.
///
/// Checked are the calls of `format-arguments`: `String.format`, `formatted` on a string
/// literal, and `printf` and `format` on `System.out` and `System.err`, with a string
/// literal as the format. Reported is an argument whose type the file shows, a primitive,
/// its box or a `String`, that the conversion does not take.
pub(crate) struct FormatConversionMismatch(RuleInfo);

impl FormatConversionMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "format-conversion-mismatch",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a format conversion gets an argument of a type it does not take, so the call throws",
        ))
    }
}

impl Default for FormatConversionMismatch {
    fn default() -> Self {
        Self::new()
    }
}

/// What a type is to a format: its name in messages, and whether `%d`, `%f`, `%c` and
/// `%t` take it. `None` for types the rule does not judge.
fn category(ty: Type) -> Option<(&'static str, [bool; 4])> {
    let (name, integral, floating, character) = match ty {
        Type::Byte => ("byte", true, false, true),
        Type::Short => ("short", true, false, true),
        Type::Int => ("int", true, false, true),
        Type::Long => ("long", true, false, false),
        Type::Char => ("char", false, false, true),
        Type::Float => ("float", false, true, false),
        Type::Double => ("double", false, true, false),
        Type::Boolean => ("boolean", false, false, false),
        Type::Class("java.lang.Byte") => ("Byte", true, false, true),
        Type::Class("java.lang.Short") => ("Short", true, false, true),
        Type::Class("java.lang.Integer") => ("Integer", true, false, true),
        Type::Class("java.lang.Long") => ("Long", true, false, false),
        Type::Class("java.lang.Character") => ("Character", false, false, true),
        Type::Class("java.lang.Float") => ("Float", false, true, false),
        Type::Class("java.lang.Double") => ("Double", false, true, false),
        Type::Class("java.lang.Boolean") => ("Boolean", false, false, false),
        Type::Class("java.math.BigInteger") => ("BigInteger", true, false, false),
        Type::Class("java.math.BigDecimal") => ("BigDecimal", false, true, false),
        t if t == STRING => ("String", false, false, false),
        _ => return None,
    };
    let time = matches!(ty, Type::Long | Type::Class("java.lang.Long"));
    Some((name, [integral, floating, character, time]))
}

impl Rule for FormatConversionMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for expr in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(expr) else { continue };
            let Some((format, args)) = format_call(&scopes, call) else { continue };
            let Some(text) = string_value(format.first_token().map_or(&b""[..], |t| t.text())) else {
                continue;
            };
            if recovered(expr) {
                continue;
            }
            let Ok(specs) = specifiers(&text) else { continue };
            // A single argument of unknown or array type may be the array of all of them.
            if args.len() == 1
                && type_of(&scopes, args[0]).is_none_or(|t| t == Type::Array || t == Type::Null)
            {
                continue;
            }
            let mut reported = Vec::new();
            for (index, conversion) in specs {
                let Some(&arg) = args.get(index - 1) else { continue };
                if reported.contains(&index) {
                    continue;
                }
                let Some(ty) = type_of(&scopes, arg) else { continue };
                let Some((name, takes)) = category(ty) else { continue };
                let (slot, wants) = match conversion.to_ascii_lowercase() {
                    b'd' | b'o' | b'x' => (0, "an integer"),
                    b'e' | b'f' | b'g' | b'a' => (1, "a floating-point number"),
                    b'c' => (2, "a character or code point"),
                    b't' => (3, "a date, a time or a `long` of milliseconds"),
                    _ => continue,
                };
                // `%a` takes no `BigDecimal`.
                let takes = takes[slot] && !(conversion.eq_ignore_ascii_case(&b'a') && name == "BigDecimal");
                if takes {
                    continue;
                }
                reported.push(index);
                let spec = format!("%{}", char::from(conversion));
                found.push((arg, format, spec, wants, name));
            }
        }
        for (arg, format, spec, wants, name) in found {
            cx.report(arg, format!("`{spec}` takes {wants}, but this argument is a `{name}`"))
                .label(format, "the format")
                .note("the call throws `IllegalFormatConversionException`")
                .emit();
        }
    }
}
