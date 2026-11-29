//! A declaration marked `!important`. It overrides the cascade, so later changes need
//! `!important` too, and the specificity of selectors stops meaning anything.

use tx0_css::kind::IMPORTANT;
use tx0_rule::Context;

declare!(
    ImportantDeclaration,
    "important-declaration",
    Strict,
    ["maintainability"],
    "a declaration is marked important"
);

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx.nodes_of(IMPORTANT).collect();
    for important in found {
        cx.report(important, "`!important` overrides the cascade").emit();
    }
}
