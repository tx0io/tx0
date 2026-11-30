use tx0_rule::Context;

use super::regex::{Node, report_each};

rule! {
    /// A long regular expression packs many decisions into one string. Splitting it,
    /// naming its groups or the `x` modifier with comments make it readable.
    ///
    /// The score counts one for each alternative after the first, each quantifier, each
    /// group and each character class, plus one for each level such a part is nested in.
    /// Reported is a pattern whose score is above the parameter `max`, 20 by default.
    ComplexRegex,
    "complex-regex",
    All,
    ["maintainability"],
    "a regular expression has more parts than the limit, so it is hard to read and to change safely",
    params: [("max", 20, "the most points a regular expression may score")],
}

/// The complexity score of a part of a pattern nested at `depth`.
fn score(node: &Node, depth: usize) -> usize {
    match node {
        Node::Seq(items) => items.iter().map(|i| score(i, depth)).sum(),
        Node::Alt(items) => {
            items.len().saturating_sub(1) * (1 + depth)
                + items.iter().map(|i| score(i, depth + 1)).sum::<usize>()
        }
        Node::Group(_, body) | Node::Repeat(body, ..) => 1 + depth + score(body, depth + 1),
        Node::Class(..) => 1 + depth,
        _ => 0,
    }
}

fn check(cx: &mut Context<'_>) {
    let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
    report_each(cx, |_, root| {
        (score(root, 0) > max).then(|| format!("this regular expression scores more than {max}"))
    });
}
