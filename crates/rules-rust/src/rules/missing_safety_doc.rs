use tx0_rule::Context;
use tx0_rust::kind::{FN, FN_KW, UNSAFE_KW, VISIBILITY};

use crate::syntax::{in_test, item_name, text};

declare! {
    /// A public `unsafe fn` puts obligations on every caller. Its documentation needs a
    /// `# Safety` section that says what they are; without it, callers can only guess what
    /// makes a call sound.
    MissingSafetyDoc, "missing-safety-doc", Recommended, Warning, ["security"],
    "a public `unsafe fn` has no `# Safety` section in its documentation"
}

impl MissingSafetyDoc {
    fn run(cx: &mut Context<'_>) {
        for function in cx.nodes_of(FN) {
            if function.child(VISIBILITY).is_none_or(|v| v.text() != b"pub") || in_test(cx, function) {
                continue;
            }
            let mut unsafe_fn = false;
            let mut docs = String::new();
            for token in function.tokens() {
                for piece in token.leading_trivia() {
                    docs.push_str(&String::from_utf8_lossy(piece.text()));
                }
                if token.kind() == UNSAFE_KW {
                    unsafe_fn = true;
                }
                if token.kind() == FN_KW {
                    break;
                }
            }
            // `#[doc = "..."]` attributes count as documentation too.
            docs.push_str(&function.tokens().take_while(|t| t.kind() != FN_KW).map(text).collect::<String>());
            if unsafe_fn && !docs.contains("# Safety") && !docs.contains("# safety") {
                let name = item_name(function).unwrap_or("this function").to_owned();
                cx.report(
                    function.child(tx0_rust::kind::NAME).unwrap_or(function),
                    format!("`{name}` is `unsafe` but documents no `# Safety` section"),
                )
                .emit();
            }
        }
    }
}
