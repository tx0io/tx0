use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{
    CASE_LABEL, COMPOUND_STMT, DEFAULT_LABEL, ENUM_SPEC, ENUMERATOR, ENUMERATOR_LIST, NAME, QUALIFIED_NAME,
    SWITCH_STMT,
};

use crate::cxx::segments;
use tx0_rule::{Context, Rule};

use super::{as_written, info};
use crate::scope::Scopes;

/// A `switch` without `default` does nothing for values its cases do not list, silently;
/// a `default` that handles or reports them says that the other values were thought of.
///
/// A `switch` whose every case names an enumerator of the same scoped enum, as
/// `case Kind::Text:`, is left alone when it lists every enumerator or the enum is declared
/// elsewhere: a `default` there would turn off the compiler's warning for an enumerator
/// added later. A `switch` over an enum of the same file that leaves enumerators out is
/// reported, by this rule and by `switch-misses-enumerator`.
pub(crate) struct SwitchWithoutDefault(RuleInfo);

impl SwitchWithoutDefault {
    pub(crate) fn new() -> Self {
        Self(info(
            "switch-without-default",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a `switch` has no `default` case",
        ))
    }
}

impl Default for SwitchWithoutDefault {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwitchWithoutDefault {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(SWITCH_STMT) {
            let Some(body) = stmt.children().last().filter(|b| b.kind() == COMPOUND_STMT) else { continue };
            let has_default = body.descendants().any(|d| {
                d.kind() == DEFAULT_LABEL && d.ancestors().find(|a| a.kind() == SWITCH_STMT) == Some(stmt)
            });
            if has_default || crate::syntax::has_directive(body) || !as_written(&scopes, stmt) {
                continue;
            }
            if over_whole_enum(cx, stmt, body) {
                continue;
            }
            let Some(keyword) = stmt.first_token() else { continue };
            let _ = keyword;
            cx.report(stmt.first_child().unwrap_or(stmt), "this `switch` has no `default` case").emit();
        }
    }
}

/// Whether every case of a `switch` names an enumerator of one scoped enum, and that enum is
/// not declared in the file or its every enumerator has a case.
fn over_whole_enum(
    cx: &Context<'_>,
    stmt: tx0_syntax::SyntaxNode<'_>,
    body: tx0_syntax::SyntaxNode<'_>,
) -> bool {
    let labels: Vec<_> = body
        .descendants()
        .filter(|n| n.kind() == CASE_LABEL)
        .filter(|n| n.ancestors().find(|a| a.kind() == SWITCH_STMT) == Some(stmt))
        .collect();
    let mut owner: Option<Vec<u8>> = None;
    let mut covered: Vec<Vec<u8>> = Vec::new();
    for label in &labels {
        let Some(segments) = label.children().find(|c| c.kind() == QUALIFIED_NAME).and_then(segments) else {
            return false;
        };
        let [.., kind, value] = segments.as_slice() else { return false };
        if owner.as_deref().is_some_and(|o| o != *kind) {
            return false;
        }
        owner = Some(kind.to_vec());
        covered.push(value.to_vec());
    }
    let Some(owner) = owner else { return false };
    let declared =
        cx.nodes_of(ENUM_SPEC).find(|e| e.child(NAME).is_some_and(|n| n.text() == owner.as_slice()));
    let Some(declared) = declared else { return true };
    let Some(list) = declared.child(ENUMERATOR_LIST) else { return true };
    list.children()
        .filter(|c| c.kind() == ENUMERATOR)
        .filter_map(|c| c.child(NAME))
        .all(|n| covered.iter().any(|c| c.as_slice() == n.text()))
}
