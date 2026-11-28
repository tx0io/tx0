//! A vendor prefix of a browser engine that no longer exists, such as `-khtml-` or
//! `-ms-` before properties that Internet Explorer alone read. No browser reads them.

use tx0_css::kind::DECLARATION;
use tx0_rule::Context;

use crate::syntax::Decl;

declare!(
    ObsoleteVendorPrefix,
    "obsolete-vendor-prefix",
    Strict,
    ["maintainability"],
    "a property has a prefix of a browser engine that is gone"
);

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(DECLARATION)
        .filter_map(Decl::of)
        .filter(|d| {
            let name = d.name();
            name.starts_with("-khtml-") || name.starts_with("-o-") || name.starts_with("-apple-")
        })
        .collect();
    for decl in found {
        cx.report(decl.property, format!("no current browser reads `{}`", decl.name())).emit();
    }
}
