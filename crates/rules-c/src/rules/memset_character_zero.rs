use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::{literal_token, unparen};

/// `memset(buf, '0', size)`: the character `'0'` is the byte 48, so the buffer is filled
/// with the digit zero rather than cleared; `0` or `'\0'` clears it.
///
/// Buffers of digits are sometimes filled so on purpose, so the rule is not in the default
/// set; the fix, which may change behaviour, writes `0`.
pub(crate) struct MemsetCharacterZero(RuleInfo);

impl MemsetCharacterZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "memset-character-zero",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`memset` fills memory with the character `'0'` where the byte zero was probably meant",
        ))
    }
}

impl Default for MemsetCharacterZero {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MemsetCharacterZero {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["memset"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"memset") {
            return;
        }
        for call in Calls::named(cx, &[b"memset"]) {
            let Some(args) = call.arguments() else { continue };
            let Some(value) = args.get(1).map(|v| unparen(*v)) else { continue };
            if args.len() != 3 || literal_token(value).is_none_or(|t| t.text() != b"'0'") {
                continue;
            }
            if !as_written(&scopes, call.node) {
                continue;
            }
            cx.report(value, "`'0'` is the digit zero, the byte 48, not the byte zero")
                .fix(Applicability::Unsafe, "fill with the byte zero", vec![replace(value, "0")])
                .emit();
        }
    }
}
