//! An `@import` after other rules. CSS reads `@import` only before everything except
//! `@charset` and `@layer` statements; later ones are ignored, and the imported styles
//! are missing.

use tx0_css::Dialect;
use tx0_css::kind::{AT_RULE, BLOCK, STYLESHEET};
use tx0_rule::Context;

use crate::syntax::{at_rule_name, dialect};

declare!(LateImport, "late-import", Default, ["bug"], "an @import comes after other rules and is ignored");

fn check(cx: &mut Context<'_>) {
    if dialect(cx) != Dialect::CSS {
        return;
    }
    let Some(sheet) = cx.nodes_of(STYLESHEET).next() else { return };
    let mut other = None;
    let mut found = Vec::new();
    for item in sheet.children() {
        let name = if item.kind() == AT_RULE { at_rule_name(item) } else { String::new() };
        match name.as_str() {
            "charset" => {}
            "layer" if item.child(BLOCK).is_none() => {}
            "import" => {
                if let Some(first) = other {
                    found.push((item, first));
                }
            }
            _ if item.kind() == tx0_syntax::SyntaxKind::ERROR => {}
            _ => other = other.or(Some(item)),
        }
    }
    for (import, first) in found {
        cx.report(import, "`@import` after other rules is ignored")
            .label(first, "the first other rule")
            .emit();
    }
}
