use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `str::from_utf8_unchecked` and `String::from_utf8_unchecked` trust the caller that the
    /// bytes are UTF-8. Bytes from files, the network or users break that promise sooner or
    /// later; the checked versions cost one pass over the bytes.
    FromUtf8Unchecked, "unchecked-utf8-conversion", Recommended, Warning, ["unsafe"],
    "bytes are turned into a string with `from_utf8_unchecked`, which is undefined behaviour if they are not valid UTF-8"
}

impl FromUtf8Unchecked {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            if c.path_ends_with(&["from_utf8_unchecked"]) || c.path_ends_with(&["from_utf8_unchecked_mut"]) {
                cx.report(call, "the bytes are not checked to be UTF-8")
                    .note("use `from_utf8` unless validity is proven")
                    .emit();
            }
        }
    }
}
