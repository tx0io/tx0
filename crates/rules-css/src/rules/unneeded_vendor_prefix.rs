//! A vendor-prefixed property that every current browser supports without the prefix,
//! such as `-webkit-border-radius` or `-moz-box-shadow`.

use tx0_css::kind::DECLARATION;
use tx0_rule::Context;

use crate::syntax::Decl;

declare!(
    UnneededVendorPrefix,
    "unneeded-vendor-prefix",
    Strict,
    ["maintainability"],
    "a property has a vendor prefix that browsers no longer need"
);

const UNNEEDED: &[&str] = &[
    "-webkit-border-radius",
    "-moz-border-radius",
    "-webkit-box-shadow",
    "-moz-box-shadow",
    "-webkit-box-sizing",
    "-moz-box-sizing",
    "-webkit-transition",
    "-moz-transition",
    "-o-transition",
    "-ms-transition",
    "-webkit-animation",
    "-moz-animation",
    "-o-animation",
    "-webkit-transform",
    "-moz-transform",
    "-o-transform",
    "-ms-transform",
    "-webkit-opacity",
    "-moz-opacity",
    "-webkit-border-image",
    "-moz-border-image",
    "-webkit-flex",
    "-ms-flex",
    "-webkit-flex-direction",
    "-webkit-flex-wrap",
    "-webkit-justify-content",
    "-webkit-align-items",
    "-webkit-columns",
    "-moz-columns",
    "-webkit-column-count",
    "-moz-column-count",
    "-webkit-column-gap",
    "-moz-column-gap",
    "-moz-background-clip",
    "-webkit-background-size",
    "-moz-background-size",
    "-o-background-size",
    "-webkit-animation-name",
    "-webkit-animation-duration",
    "-webkit-transition-duration",
    "-webkit-transform-origin",
    "-moz-transform-origin",
    "-ms-transform-origin",
];

fn check(cx: &mut Context<'_>) {
    let decls: Vec<_> = cx.nodes_of(DECLARATION).filter_map(Decl::of).collect();
    for decl in decls {
        let name = decl.name();
        if UNNEEDED.contains(&name.as_str()) {
            let bare = crate::data::unprefixed(&name).0.to_owned();
            cx.report(decl.property, format!("browsers support `{bare}` without the prefix")).emit();
        }
    }
}
