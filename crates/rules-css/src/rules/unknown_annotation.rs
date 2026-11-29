//! A `!` annotation other than `!important`, such as `!imporant` or `!importnat`. The
//! declaration is dropped. SCSS flags such as `!default` are left alone in SCSS.

use tx0_css::Dialect;
use tx0_css::kind::{FLAG, IDENT};
use tx0_rule::Context;

use crate::syntax::dialect;

declare!(
    UnknownAnnotation,
    "unknown-annotation",
    Recommended,
    ["bug"],
    "a declaration has a ! annotation that does not exist"
);

fn check(cx: &mut Context<'_>) {
    let dialect = dialect(cx);
    let found: Vec<_> = cx
        .nodes_of(FLAG)
        .filter_map(|f| {
            let word = String::from_utf8_lossy(f.child_token(IDENT)?.text()).to_ascii_lowercase();
            let known = match dialect {
                Dialect::SCSS => matches!(word.as_str(), "default" | "global" | "optional"),
                _ => word == "ie",
            };
            (!known).then_some((f, word))
        })
        .collect();
    for (flag, word) in found {
        cx.report(flag, format!("`!{word}` is not an annotation; the declaration is dropped")).emit();
    }
}
