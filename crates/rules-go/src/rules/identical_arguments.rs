use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{arguments, called, is_builtin_call, may_vary, same_tokens};

/// `bytes.Equal(a, a)`, `strings.ReplaceAll(s, old, old)` or `copy(dst, dst)`: comparing a
/// value with itself is always true, replacing a text with itself and copying a slice onto
/// itself change nothing. One of the two arguments was meant to be something else.
///
/// The function must be the builtin `copy`, or one of `strings` and `bytes` that compares
/// two texts or replaces one by another, `reflect.DeepEqual`, `errors.Is`, `math.Max` or
/// `math.Min`, resolved through the imports of the file. The two arguments must consist of
/// the same tokens and contain no calls or receives, which could give a different value
/// each time.
pub(crate) struct IdenticalArguments(RuleInfo);

impl IdenticalArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-arguments",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a function that compares or replaces is given the same expression twice",
        ))
    }
}

impl Default for IdenticalArguments {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IdenticalArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let (name, pair) = if is_builtin_call(&scopes, call, "copy") {
                ("copy".to_owned(), [0, 1])
            } else {
                let Some((package, function)) = called(&scopes, call) else { continue };
                let Some(pair) = pair_of(package, function) else { continue };
                let short = package.rsplit(|&b| b == b'/').next().unwrap_or(package);
                (format!("{}.{}", String::from_utf8_lossy(short), String::from_utf8_lossy(function)), pair)
            };
            let args = arguments(call);
            let (Some(a), Some(b)) = (args.get(pair[0]), args.get(pair[1])) else { continue };
            if !same_tokens(*a, *b) || may_vary(*a) {
                continue;
            }
            let text = cx.text_of(*a).to_owned();
            cx.report(*b, format!("`{name}` is given `{text}` twice"))
                .label(*a, "the same expression")
                .emit();
        }
    }
}

/// The positions of the two arguments that must differ, for the functions of a package.
fn pair_of(package: &[u8], function: &[u8]) -> Option<[usize; 2]> {
    match (package, function) {
        (b"strings" | b"bytes", b"Replace" | b"ReplaceAll") => Some([1, 2]),
        (
            b"strings" | b"bytes",
            b"Compare" | b"Contains" | b"EqualFold" | b"HasPrefix" | b"HasSuffix" | b"Index" | b"LastIndex",
        )
        | (b"bytes", b"Equal")
        | (b"reflect", b"DeepEqual")
        | (b"errors", b"Is")
        | (b"math", b"Max" | b"Min") => Some([0, 1]),
        _ => None,
    }
}
