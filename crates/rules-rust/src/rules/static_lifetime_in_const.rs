use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// The type of a `const` or `static` can only hold `'static` references, so
    /// `const NAME: &'static str` says the same as `const NAME: &str`.
    StaticLifetimeInConst, "static-lifetime-in-const", Strict, Warning, ["style"],
    "a `const` or `static` spells out `'static` on a reference, which is implied there"
}

impl StaticLifetimeInConst {
    fn run(cx: &mut Context<'_>) {
        for item in cx.nodes_of(CONST).chain(cx.nodes_of(STATIC)) {
            for ty in item.children().filter(|c| c.kind() == REF_TYPE) {
                let Some(lifetime) =
                    ty.child_tokens().find(|t| t.kind() == LIFETIME && text(*t) == "'static")
                else {
                    continue;
                };
                let range = lifetime.text_range();
                let end = lifetime.next_token().map_or(range.end, |t| t.text_range().start);
                cx.report(ty, "`'static` is implied for references in constants and statics")
                    .fix(
                        tx0_diagnostics::Applicability::Safe,
                        "remove `'static`",
                        vec![tx0_diagnostics::Edit {
                            span: tx0_diagnostics::Span::new(range.start, end),
                            replacement: String::new(),
                        }],
                    )
                    .emit();
            }
        }
    }
}
