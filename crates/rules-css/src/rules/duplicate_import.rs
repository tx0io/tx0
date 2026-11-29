//! The same file imported twice. The second import loads and applies it again.

use tx0_css::kind::{AT_RULE, PRELUDE};
use tx0_rule::Context;

use crate::syntax::{at_rule_name, collapsed};

declare!(
    DuplicateImport,
    "duplicate-import",
    Recommended,
    ["smell"],
    "a stylesheet imports the same file twice"
);

fn check(cx: &mut Context<'_>) {
    let imports: Vec<_> =
        cx.nodes_of(AT_RULE).filter(|r| matches!(at_rule_name(*r).as_str(), "import" | "use")).collect();
    let mut seen: Vec<(String, tx0_syntax::SyntaxNode<'_>)> = Vec::new();
    for import in imports {
        let Some(prelude) = import.child(PRELUDE) else { continue };
        let key = collapsed(prelude);
        if let Some((_, first)) = seen.iter().find(|(k, _)| *k == key) {
            cx.report(import, format!("{key} is imported above already"))
                .label(*first, "the first import")
                .emit();
        } else {
            seen.push((key, import));
        }
    }
}
