//! A pseudo-element written with one colon, as `:before`. Browsers accept it for the four
//! pseudo-elements of CSS 2, but two colons tell pseudo-elements from pseudo-classes. The
//! fix adds the colon.

use tx0_css::kind::{COLON, IDENT, PSEUDO};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::Context;

declare!(
    SingleColonPseudoElement,
    "single-colon-pseudo-element",
    Strict,
    ["style"],
    "a pseudo-element is written with a single colon"
);

fn check(cx: &mut Context<'_>) {
    let pseudos: Vec<_> = cx.nodes_of(PSEUDO).collect();
    for pseudo in pseudos {
        if pseudo.child_tokens().filter(|t| t.kind() == COLON).count() != 1 {
            continue;
        }
        let Some(name) = pseudo.child_token(IDENT) else { continue };
        let lower = name.text().to_ascii_lowercase();
        if matches!(lower.as_slice(), b"before" | b"after" | b"first-line" | b"first-letter") {
            let at = pseudo.text_range().start;
            let word = String::from_utf8_lossy(&lower).into_owned();
            cx.report(pseudo, format!("`:{word}` is a pseudo-element; write `::{word}`"))
                .fix(
                    Applicability::Safe,
                    "use two colons",
                    vec![Edit { span: Span::new(at, at), replacement: ":".to_owned() }],
                )
                .emit();
        }
    }
}
