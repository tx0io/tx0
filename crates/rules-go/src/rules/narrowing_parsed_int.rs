use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BINARY_EXPR, CALL_EXPR, NAME};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes, Target};
use crate::syntax::{arguments, called, declared_call, enclosing_function, int_value, unparen};

/// `n, _ := strconv.Atoi(s); buf := make([]byte, int32(n))`: `Atoi` returns an `int` of 64
/// bits on most platforms, and converting it to a smaller integer keeps only the low bits,
/// so a large input wraps around to a small or negative number and passes later checks.
/// `strconv.ParseInt(s, 10, 32)` reports values that do not fit; a bounds check before the
/// conversion works as well.
///
/// Reported is a conversion to `int8`, `int16`, `int32`, `uint8`, `uint16` or `uint32` of
/// a variable declared with the result of `strconv.Atoi`, or of `strconv.ParseInt` or
/// `ParseUint` with a bit size of 64 or 0, when the function never compares the variable
/// nor passes it to a function whose name suggests a check, such as `validatePort`.
pub(crate) struct NarrowingParsedInt(RuleInfo);

impl NarrowingParsedInt {
    pub(crate) fn new() -> Self {
        Self(info(
            "narrowing-parsed-int",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-190"],
            "a parsed integer is converted to a smaller type without a bounds check, so it may wrap",
        ))
    }
}

impl Default for NarrowingParsedInt {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NarrowingParsedInt {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"strconv") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = call.first_child() else { continue };
            if !matches!(target.text(), b"int8" | b"int16" | b"int32" | b"uint8" | b"uint16" | b"uint32")
                || !matches!(scopes.resolve(target), Target::Builtin(_))
            {
                continue;
            }
            let [value] = arguments(call)[..] else { continue };
            let value = unparen(value);
            if value.kind() != NAME {
                continue;
            }
            let Target::Decl(decl) = scopes.resolve(value) else { continue };
            let Some(parse) = declared_call(decl) else { continue };
            let wide = match called(&scopes, parse) {
                Some((b"strconv", b"Atoi")) => true,
                Some((b"strconv", b"ParseInt" | b"ParseUint")) => arguments(parse)
                    .get(2)
                    .and_then(|b| int_value(*b))
                    .is_some_and(|bits| bits == 64 || bits == 0),
                _ => false,
            };
            if !wide {
                continue;
            }
            let compared = enclosing_function(call).is_some_and(|f| {
                f.descendants().filter(|n| n.kind() == BINARY_EXPR).any(|e| {
                    crate::syntax::operator(e).is_some_and(|op| {
                        [tx0_go::kind::LT, tx0_go::kind::LT_EQ, tx0_go::kind::GT, tx0_go::kind::GT_EQ]
                            .contains(&op)
                    }) && e
                        .children()
                        .any(|o| matches!(scopes.resolve(unparen(o)), Target::Decl(d) if d.name == decl.name))
                })
            });
            // A call such as `validatePort(n)` checks the value.
            let validated = enclosing_function(call).is_some_and(|f| {
                f.descendants().filter(|n| n.kind() == CALL_EXPR).any(|c| {
                    let callee = c.first_child().map(|n| n.text().to_ascii_lowercase()).unwrap_or_default();
                    let checks = [&b"valid"[..], b"check", b"range", b"bound", b"limit"]
                        .iter()
                        .any(|w| callee.windows(w.len()).any(|x| x == *w));
                    checks && arguments(c).iter().any(|a| unparen(*a).text() == value.text())
                })
            });
            if !compared && !validated {
                cx.report(call, format!("`{}` may not fit and wraps around", cx.text_of(value)))
                    .note("parse with the bit size of the target type, or check the bounds first")
                    .emit();
            }
        }
    }
}
