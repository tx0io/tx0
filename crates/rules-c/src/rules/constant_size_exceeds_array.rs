use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::{Calls, array_length, char_array, constant, name_of};
use crate::scope::{DeclKind, Scopes};

/// `char buf[16]; memset(buf, 0, 32);` or `fgets(buf, 64, f)`: the size passed with the
/// buffer is a constant larger than the array, so the function reads or writes past its
/// end.
///
/// The array must be a variable, not a parameter, declared in the file with a literal
/// length and with elements of a character type, so that the length counts bytes; the
/// size must be written with literals.
pub(crate) struct ConstantSizeExceedsArray(RuleInfo);

impl ConstantSizeExceedsArray {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-size-exceeds-array",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-787"],
            "a constant size given with an array is larger than the array",
        ))
    }
}

impl Default for ConstantSizeExceedsArray {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantSizeExceedsArray {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let functions: [(&[u8], &[usize], usize); 11] = [
            (b"memset", &[0], 2),
            (b"memcpy", &[0, 1], 2),
            (b"memmove", &[0, 1], 2),
            (b"memcmp", &[0, 1], 2),
            (b"strncpy", &[0], 2),
            (b"fgets", &[0], 1),
            (b"snprintf", &[0], 1),
            (b"vsnprintf", &[0], 1),
            (b"bzero", &[0], 1),
            (b"read", &[1], 2),
            (b"strlcpy", &[0], 2),
        ];
        let names: Vec<&[u8]> = functions.iter().map(|f| f.0).collect();
        for call in Calls::named(cx, &names) {
            let Some(&(_, buffers, size)) = functions.iter().find(|f| f.0 == call.name()) else { continue };
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let Some(value) = args.get(size).and_then(|s| constant(*s)) else { continue };
            for &b in buffers {
                let Some(decl) = args.get(b).and_then(|a| scopes.decl_of(*a)) else { continue };
                if decl.kind == DeclKind::Parameter || !char_array(&decl) {
                    continue;
                }
                let Some(length) = array_length(&decl) else { continue };
                if value <= i128::from(length) || !as_written(&scopes, call.node) {
                    continue;
                }
                let function = String::from_utf8_lossy(call.name()).into_owned();
                let name = name_of(decl.name);
                cx.report(
                    args[size],
                    format!(
                        "`{function}` is given a size of {value} for `{name}`, which holds {length} bytes"
                    ),
                )
                .label(decl.node, "declared here")
                .emit();
                break;
            }
        }
    }
}
