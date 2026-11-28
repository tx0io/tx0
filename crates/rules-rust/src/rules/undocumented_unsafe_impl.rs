use tx0_rule::Context;
use tx0_rust::kind::{IMPL, UNSAFE_KW};

use crate::syntax::comments_before;

declare! {
    /// `unsafe impl Send for T {}` promises the compiler something about `T` it cannot check,
    /// as that it is safe to move to another thread. A `// SAFETY:` comment before the
    /// implementation says why the promise holds.
    UndocumentedUnsafeImpl, "undocumented-unsafe-impl", Recommended, Warning, ["security"],
    "an `unsafe impl` has no `// SAFETY:` comment"
}

impl UndocumentedUnsafeImpl {
    fn run(cx: &mut Context<'_>) {
        for item in cx.nodes_of(IMPL) {
            let Some(keyword) = item.child_token(UNSAFE_KW) else { continue };
            let mut comments = String::new();
            for token in item.tokens() {
                comments.push_str(&comments_before(token));
                if token == keyword {
                    break;
                }
            }
            if !comments.to_ascii_lowercase().contains("safety") {
                cx.report(item, "this `unsafe impl` does not say why it is sound").emit();
            }
        }
    }
}
