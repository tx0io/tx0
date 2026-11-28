use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::literal_string;

/// `fopen(path, "rw")` or `fopen(path, "+r")`: a mode must start with `r`, `w` or `a`,
/// optionally followed by `+` and the letters the C library accepts after it, such as
/// `b`, `x` and glibc's `e`, `m` and `c`. Anything else is undefined; glibc fails or
/// silently reads the first letter only.
///
/// The mode must be a string literal given to the C library's `fopen`, `freopen` or
/// `fdopen`. A `,ccs=` suffix, which Windows accepts, is allowed.
pub(crate) struct InvalidOpenMode(RuleInfo);

impl InvalidOpenMode {
    pub(crate) fn new() -> Self {
        Self(info(
            "invalid-open-mode",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a stream is opened with a mode string that the C library does not define",
        ))
    }
}

impl Default for InvalidOpenMode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InvalidOpenMode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["fopen", "freopen", "fdopen"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"fopen", b"freopen", b"fdopen"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let Some(mode) = args.get(1) else { continue };
            let Some(text) = literal_string(*mode) else { continue };
            if valid(&text) || !as_written(&scopes, call.node) {
                continue;
            }
            let shown = String::from_utf8_lossy(&text).into_owned();
            cx.report(*mode, format!("\"{shown}\" is not a mode the C library defines"))
                .note("a mode starts with `r`, `w` or `a`, optionally followed by `+` and `b`")
                .emit();
        }
    }
}

fn valid(mode: &[u8]) -> bool {
    let mode = mode.split(|&b| b == b',').next().unwrap_or(mode);
    let Some((first, rest)) = mode.split_first() else { return false };
    if !matches!(first, b'r' | b'w' | b'a') {
        return false;
    }
    let mut seen = Vec::new();
    for &b in rest {
        if !b"+bxemctNSRTD".contains(&b) || seen.contains(&b) {
            return false;
        }
        seen.push(b);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::valid;

    #[test]
    fn modes() {
        for mode in ["r", "w+", "ab", "rb+", "r+b", "wx", "re", "w,ccs=UTF-8", "rt"] {
            assert!(valid(mode.as_bytes()), "{mode}");
        }
        for mode in ["", "rw", "+r", "x", "r++", "read", "wr"] {
            assert!(!valid(mode.as_bytes()), "{mode}");
        }
    }
}
