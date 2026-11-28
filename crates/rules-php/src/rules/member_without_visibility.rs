use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::has_modifier;

rule! {
    /// `function save()` or `const LIMIT = 3;` in a class without `public`, `protected` or
    /// `private`: the member is public by default, which a reader cannot tell from
    /// intent. The fix writes `public`, which is what PHP does already. Interfaces, whose
    /// members are always public, are left alone.
    MemberWithoutVisibility,
    "member-without-visibility",
    Strict,
    Note,
    ["style"],
    "a method or constant of a class has no visibility",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for body in cx.nodes_of(CLASS_BODY) {
        if body.parent().is_some_and(|p| p.kind() == INTERFACE_DECL) {
            continue;
        }
        for member in body.children().filter(|m| matches!(m.kind(), METHOD_DECL | CONST_DECL)) {
            if [PUBLIC_KW, PROTECTED_KW, PRIVATE_KW].iter().any(|k| has_modifier(member, *k)) {
                continue;
            }
            let keyword = if member.kind() == METHOD_DECL { FUNCTION_KW } else { CONST_KW };
            let Some(start) = member
                .child(MODIFIERS)
                .and_then(tx0_syntax::SyntaxNode::first_token)
                .or_else(|| member.child_tokens().find(|t| t.kind() == keyword))
            else {
                continue;
            };
            let at = start.text_range().start;
            let what = if member.kind() == METHOD_DECL { "method" } else { "constant" };
            found.push((member, at, what));
        }
    }
    for (member, at, what) in found {
        let name = member
            .child(NAME)
            .or_else(|| member.children().find(|c| c.kind() == CONST_ITEM).and_then(|c| c.child(NAME)));
        cx.report(name.unwrap_or(member), format!("this {what} has no visibility"))
            .fix(
                Applicability::Safe,
                "write `public`",
                vec![Edit { span: Span::new(at, at), replacement: "public ".to_owned() }],
            )
            .emit();
    }
}
