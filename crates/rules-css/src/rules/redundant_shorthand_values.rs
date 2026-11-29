//! A `margin` or `padding` with more values than needed, as `margin: 0 0 0 0` or
//! `padding: 4px 8px 4px 8px`. The shorter form means the same. The fix writes it.

use tx0_css::kind::DECLARATION;
use tx0_diagnostics::Applicability;
use tx0_rule::Context;

use crate::syntax::Decl;

declare!(
    RedundantShorthandValues,
    "redundant-shorthand-values",
    Strict,
    ["style"],
    "a box shorthand repeats values it could leave out"
);

/// The shortest equivalent list of the four box values.
fn shortest(values: &[String]) -> Vec<String> {
    let mut v: Vec<String> = match values.len() {
        1 => vec![values[0].clone(); 4],
        2 => vec![values[0].clone(), values[1].clone(), values[0].clone(), values[1].clone()],
        3 => vec![values[0].clone(), values[1].clone(), values[2].clone(), values[1].clone()],
        _ => values.to_vec(),
    };
    if v[3] == v[1] {
        v.pop();
        if v[2] == v[0] {
            v.pop();
            if v[1] == v[0] {
                v.pop();
            }
        }
    }
    v
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for decl in cx.nodes_of(DECLARATION).filter_map(Decl::of) {
        if !matches!(
            decl.name().as_str(),
            "margin" | "padding" | "inset" | "border-width" | "border-color" | "border-style"
        ) {
            continue;
        }
        let parts = decl.parts();
        if parts.len() < 2 || parts.len() > 4 || parts.iter().any(|p| p.into_token().is_none()) {
            continue;
        }
        let values: Vec<String> = parts
            .iter()
            .filter_map(|p| p.into_token())
            .map(|t| String::from_utf8_lossy(t.text()).into_owned())
            .collect();
        let short = shortest(&values);
        if short.len() < values.len() {
            found.push((decl, short.join(" ")));
        }
    }
    for (decl, short) in found {
        let value = decl.value.expect("a value with parts");
        let important = if decl.important() { " !important" } else { "" };
        cx.report(decl.node, format!("`{}` means the same as `{short}`", decl.value_text()))
            .fix(
                Applicability::Safe,
                "write the shorter form",
                vec![tx0_rule::replace(value, format!("{short}{important}"))],
            )
            .emit();
    }
}
