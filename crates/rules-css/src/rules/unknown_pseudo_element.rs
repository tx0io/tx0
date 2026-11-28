//! A pseudo-element that CSS does not define, such as `::befor`. The browser drops the
//! whole rule.

use tx0_css::kind::{COLON, IDENT, PSEUDO};
use tx0_rule::Context;

use crate::data::{PSEUDO_ELEMENTS, listed, unprefixed};

declare!(
    UnknownPseudoElement,
    "unknown-pseudo-element",
    Recommended,
    ["bug"],
    "a selector uses a pseudo-element that does not exist"
);

fn check(cx: &mut Context<'_>) {
    let pseudos: Vec<_> = cx.nodes_of(PSEUDO).collect();
    for pseudo in pseudos {
        if pseudo.child_tokens().filter(|t| t.kind() == COLON).count() != 2 {
            continue;
        }
        let Some(name) = pseudo.child_token(IDENT) else { continue };
        let name = String::from_utf8_lossy(name.text()).to_ascii_lowercase();
        if unprefixed(&name).1 || listed(PSEUDO_ELEMENTS, &name) {
            continue;
        }
        cx.report(pseudo, format!("`::{name}` is not a pseudo-element")).emit();
    }
}
