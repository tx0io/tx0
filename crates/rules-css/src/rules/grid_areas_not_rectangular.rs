//! A `grid-template-areas` whose rows have different numbers of cells, or whose named
//! areas are not rectangles. The declaration is invalid and the layout falls apart.

use tx0_css::kind::{DECLARATION, STRING};
use tx0_rule::Context;

use crate::syntax::Decl;

declare!(
    GridAreasNotRectangular,
    "grid-areas-not-rectangular",
    Default,
    ["bug"],
    "grid template areas are not a rectangle of rectangular areas"
);

/// Why the rows of areas are invalid, if they are.
fn problem(rows: &[Vec<String>]) -> Option<String> {
    let width = rows.first()?.len();
    if rows.iter().any(|r| r.len() != width) {
        return Some("the rows have different numbers of cells".to_owned());
    }
    let mut names: Vec<&String> = rows.iter().flatten().filter(|c| !c.chars().all(|ch| ch == '.')).collect();
    names.sort();
    names.dedup();
    for name in names {
        let cells: Vec<(usize, usize)> = rows
            .iter()
            .enumerate()
            .flat_map(|(r, row)| row.iter().enumerate().filter(|(_, c)| *c == name).map(move |(c, _)| (r, c)))
            .collect();
        let (r0, r1) = (cells.iter().map(|c| c.0).min()?, cells.iter().map(|c| c.0).max()?);
        let (c0, c1) = (cells.iter().map(|c| c.1).min()?, cells.iter().map(|c| c.1).max()?);
        if cells.len() != (r1 - r0 + 1) * (c1 - c0 + 1) {
            return Some(format!("the area `{name}` is not a rectangle"));
        }
    }
    None
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for decl in cx.nodes_of(DECLARATION).filter_map(Decl::of) {
        if !matches!(decl.name().as_str(), "grid-template-areas") {
            continue;
        }
        let parts = decl.parts();
        if parts.iter().any(|p| p.kind() != STRING) || parts.is_empty() {
            continue;
        }
        let rows: Vec<Vec<String>> = parts
            .iter()
            .filter_map(|p| p.into_token())
            .map(|t| {
                String::from_utf8_lossy(t.text())
                    .trim_matches(['"', '\''])
                    .split_whitespace()
                    .map(str::to_owned)
                    .collect()
            })
            .collect();
        if let Some(problem) = problem(&rows) {
            found.push((decl.node, problem));
        }
    }
    for (node, problem) in found {
        cx.report(node, format!("{problem}; the declaration is invalid")).emit();
    }
}
