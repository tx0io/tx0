//! `@import` of a Sass file in SCSS. Dart Sass deprecated it in favor of `@use` and
//! `@forward`, which load a file once and keep its names in a namespace, and plans to
//! remove it. Imports of plain CSS files and URLs are left alone.

use tx0_css::Dialect;
use tx0_css::kind::{AT_RULE, PRELUDE};
use tx0_rule::Context;

use crate::syntax::{at_rule_name, collapsed, dialect};

declare!(
    SassImportDeprecated,
    "sass-import-deprecated",
    Recommended,
    ["maintainability"],
    "an SCSS file loads another with the deprecated @import"
);

fn check(cx: &mut Context<'_>) {
    if dialect(cx) != Dialect::SCSS {
        return;
    }
    let found: Vec<_> = cx
        .nodes_of(AT_RULE)
        .filter(|r| at_rule_name(*r) == "import")
        .filter(|r| {
            r.child(PRELUDE).is_some_and(|p| {
                let text = collapsed(p).to_ascii_lowercase();
                !(text.contains(".css")
                    || text.contains("url(")
                    || text.contains("http")
                    || text.contains(" screen")
                    || text.contains(" print"))
            })
        })
        .collect();
    for rule in found {
        cx.report(rule, "`@import` of Sass files is deprecated; use `@use` or `@forward`").emit();
    }
}
