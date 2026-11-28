use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `for i in 0..v.len() { use(v[i]) }` checks bounds on every access and hides that the
    /// loop visits each element; `for x in &v` or `.iter().enumerate()` says it directly.
    IndexLoop, "loop-over-indices", Strict, Warning, ["style"],
    "a loop runs over `0..v.len()` and only uses the index to read `v[i]`"
}

impl IndexLoop {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(FOR_EXPR) {
            let Some(pattern) = expr.first_child().filter(|p| p.kind() == IDENT_PAT) else { continue };
            let Some(index) = pattern.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token).map(text)
            else {
                continue;
            };
            let Some(range) = expr.children().find(|c| c.kind() == RANGE_EXPR) else { continue };
            let bounds: Vec<_> = range.children().collect();
            let [start, end] = bounds.as_slice() else { continue };
            if int_value(*start) != Some(0) || range.child_token(DOT2_EQ).is_some() {
                continue;
            }
            let Some(len) = MethodCall::of(*end).filter(|m| m.named("len") && m.arg_count() == 0) else {
                continue;
            };
            let Some(collection) = simple_name(len.receiver) else { continue };
            let Some(body) = expr.child(BLOCK) else { continue };
            let uses: Vec<_> = body.descendants().filter(|d| simple_name(*d) == Some(index)).collect();
            let only_indexing = !uses.is_empty()
                && uses.iter().all(|u| {
                    u.parent().is_some_and(|p| {
                        p.kind() == INDEX_EXPR
                            && p.first_child().and_then(simple_name) == Some(collection)
                            && p.children().nth(1).is_some_and(|i| i.id() == u.id())
                    })
                });
            if !only_indexing {
                continue;
            }
            let Some(keyword) = expr.child_token(FOR_KW) else { continue };
            report_at(
                cx,
                keyword,
                format!("the loop only reads `{collection}[{index}]`; iterate over `{collection}` instead"),
            )
            .emit();
        }
    }
}
