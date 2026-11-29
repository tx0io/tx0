use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// A string's length in bytes is stored; counting its bytes one by one gives the same
    /// number slowly.
    BytesCount, "bytes-count", Strict, Warning, ["performance"],
    "`s.bytes().count()` walks the string to count what `s.len()` knows"
}

impl BytesCount {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("count") || c.arg_count() != 0 {
                continue;
            }
            let Some(bytes) = MethodCall::of(c.receiver) else { continue };
            if bytes.named("bytes") && bytes.arg_count() == 0 {
                cx.report(call, "`len()` gives the number of bytes directly").emit();
            }
        }
    }
}
