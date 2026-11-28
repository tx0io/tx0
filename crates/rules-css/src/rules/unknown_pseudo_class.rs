//! A pseudo-class that CSS does not define, such as `:hovr`. The browser drops the whole
//! rule, since a selector list with one invalid selector is invalid.

use tx0_css::kind::{COLON, IDENT, PSEUDO};
use tx0_rule::Context;

use crate::data::{PSEUDO_CLASSES, PSEUDO_ELEMENTS, listed, unprefixed};

declare!(
    UnknownPseudoClass,
    "unknown-pseudo-class",
    Recommended,
    ["bug"],
    "a selector uses a pseudo-class that does not exist"
);

fn check(cx: &mut Context<'_>) {
    let pseudos: Vec<_> = cx.nodes_of(PSEUDO).collect();
    for pseudo in pseudos {
        if pseudo.child_tokens().filter(|t| t.kind() == COLON).count() != 1 {
            continue;
        }
        let Some(name) = pseudo.child_token(IDENT) else { continue };
        let name = String::from_utf8_lossy(name.text()).to_ascii_lowercase();
        if unprefixed(&name).1 || listed(PSEUDO_CLASSES, &name) || listed(PSEUDO_ELEMENTS, &name) {
            continue;
        }
        cx.report(pseudo, format!("`:{name}` is not a pseudo-class")).emit();
    }
}
