use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_php::kind::{L_PAREN, LIST_EXPR, LIST_KW, R_PAREN};
use tx0_rule::Context;

rule! {
    /// `list($a, $b) = $pair;`: since PHP 7.1 the short form `[$a, $b] = $pair;` does the
    /// same and matches how arrays are written. The fix rewrites the brackets.
    ///
    /// Reported only where `composer.json` requires PHP 7.1 or later.
    ListSyntax,
    "list-syntax",
    All,
    Note,
    ["style"],
    "an array is destructured with `list(...)` instead of `[...]`",
    php: (7, 1),
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("list(") && !cx.text_has("list (") {
        return;
    }
    let mut found = Vec::new();
    for list in cx.nodes_of(LIST_EXPR) {
        let tokens: Vec<_> = list.child_tokens().collect();
        let (Some(kw), Some(open), Some(close)) = (
            tokens.iter().find(|t| t.kind() == LIST_KW),
            tokens.iter().find(|t| t.kind() == L_PAREN),
            tokens.iter().rev().find(|t| t.kind() == R_PAREN),
        ) else {
            continue;
        };
        let (k, o, c) = (kw.text_range(), open.text_range(), close.text_range());
        found.push((
            list,
            vec![
                Edit { span: Span::new(k.start, o.end), replacement: "[".to_owned() },
                Edit { span: Span::new(c.start, c.end), replacement: "]".to_owned() },
            ],
        ));
    }
    for (list, edits) in found {
        cx.report(list, "`list()` is the long form of `[...]`")
            .fix(Applicability::Safe, "use `[...]`", edits)
            .emit();
    }
}
