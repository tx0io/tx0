use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::has_modifier;

rule! {
    /// A private constant that nothing in its class uses: it is dead code, or the code
    /// that should use it repeats its value. Classes that use traits, which can reach
    /// private members, and classes that look up constants by name with `constant()` or
    /// reflection are left alone.
    UnusedPrivateConstant,
    "unused-private-constant",
    Recommended,
    Warning,
    ["smell"],
    "a private constant is never used in its class",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("private const") {
        return;
    }
    let mut found = Vec::new();
    for body in cx.nodes_of(CLASS_BODY) {
        if body.children().any(|m| m.kind() == TRAIT_USE) {
            continue;
        }
        let class = body.parent().unwrap_or(body);
        let text = String::from_utf8_lossy(class.text());
        if text.contains("constant(") || text.contains("Reflection") {
            continue;
        }
        let used: Vec<String> = class
            .descendants()
            .filter(|d| d.kind() == CLASS_CONST)
            .filter_map(|d| d.child_tokens().last())
            .map(|t| String::from_utf8_lossy(t.text()).into_owned())
            .collect();
        for decl in body.children().filter(|m| m.kind() == CONST_DECL && has_modifier(*m, PRIVATE_KW)) {
            for item in decl.children().filter(|c| c.kind() == CONST_ITEM) {
                let Some(name) = item.child(NAME) else { continue };
                let name_text = crate::syntax::text(name);
                if !used.contains(&name_text) {
                    found.push((name, name_text));
                }
            }
        }
    }
    for (node, name) in found {
        cx.report(node, format!("the private constant `{name}` is never used")).emit();
    }
}
