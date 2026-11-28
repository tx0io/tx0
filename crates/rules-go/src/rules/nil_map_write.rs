use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ASSIGN_STMT, BLOCK, IDENT, INC_DEC_STMT, INDEX_EXPR, MAP_TYPE, NAME, VAR_DECL, VAR_SPEC};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{statements, unparen};

/// ```go
/// var counts map[string]int
/// counts["a"]++
/// ```
/// A map declared without a value is nil, and writing to a nil map panics. It is made with
/// `make` or a composite literal first.
///
/// Reported is the first statement after `var m map[K]V`, in the same block, that writes
/// an element of `m` by assignment or `++`/`--`, when no statement between them mentions
/// `m` in any other way.
pub(crate) struct NilMapWrite(RuleInfo);

impl NilMapWrite {
    pub(crate) fn new() -> Self {
        Self(info(
            "nil-map-write",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an element is written to a map that was declared without a value and is nil, which panics",
        ))
    }
}

impl Default for NilMapWrite {
    fn default() -> Self {
        Self::new()
    }
}

/// The name of a map variable that a `var` statement declares without a value.
fn nil_map(stmt: SyntaxNode<'_>) -> Option<&[u8]> {
    let decl = stmt.children().find(|c| c.kind() == VAR_DECL).or((stmt.kind() == VAR_DECL).then_some(stmt))?;
    let specs: Vec<_> = decl.children().filter(|c| c.kind() == VAR_SPEC).collect();
    let [spec] = specs[..] else { return None };
    let names: Vec<_> = spec.child_tokens().filter(|t| t.kind() == IDENT).collect();
    let [name] = names[..] else { return None };
    let children: Vec<_> = spec.children().collect();
    let [ty] = children[..] else { return None };
    (ty.kind() == MAP_TYPE && spec.child_token(tx0_go::kind::EQ).is_none()).then(|| name.text())
}

/// Whether a statement writes an element of the map `name`.
fn writes(stmt: SyntaxNode<'_>, name: &[u8]) -> bool {
    let target = match stmt.kind() {
        k if k == ASSIGN_STMT => stmt.first_child().and_then(tx0_syntax::SyntaxNode::first_child),
        k if k == INC_DEC_STMT => stmt.first_child(),
        _ => None,
    };
    let Some(target) = target.map(unparen) else { return false };
    target.kind() == INDEX_EXPR
        && target.first_child().map(unparen).is_some_and(|m| m.kind() == NAME && m.text() == name)
}

impl Rule for NilMapWrite {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("map[") {
            return;
        }
        for block in cx.nodes_of(BLOCK) {
            let stmts = statements(block);
            for (i, stmt) in stmts.iter().enumerate() {
                let Some(name) = nil_map(*stmt) else { continue };
                for later in &stmts[i + 1..] {
                    if writes(*later, name) {
                        cx.report(
                            *later,
                            format!("`{}` is nil here; writing to it panics", String::from_utf8_lossy(name)),
                        )
                        .note("make the map first, as with `make`")
                        .emit();
                        break;
                    }
                    if later.descendants().any(|n| n.kind() == NAME && n.text() == name) {
                        break;
                    }
                }
            }
        }
    }
}
