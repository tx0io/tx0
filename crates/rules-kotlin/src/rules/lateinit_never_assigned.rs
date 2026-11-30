use std::collections::HashSet;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::*;

/// A `lateinit` property promises to be assigned before it is read. A private one can only
/// be assigned in its own file, so when the file reads it but assigns it nowhere, every
/// read throws `UninitializedPropertyAccessException`. Usually the assignment was lost in
/// a refactoring, or written to a local variable of the same name.
///
/// Properties with annotations, which frameworks fill by reflection (`@Inject`, `@Mock`,
/// `@BindView` and the like), and properties named in a callable reference such as
/// `::name`, are left alone. Any assignment to the name in the file counts, whatever the
/// receiver.
pub(crate) struct LateinitNeverAssigned(RuleInfo);

impl LateinitNeverAssigned {
    pub(crate) fn new() -> Self {
        Self(info(
            "lateinit-never-assigned",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a private `lateinit` property is read but never assigned in its file",
        ))
    }
}

impl Default for LateinitNeverAssigned {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LateinitNeverAssigned {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("lateinit") {
            return;
        }
        let mut assigned: Option<HashSet<&str>> = None;
        let mut referenced: Option<HashSet<&str>> = None;
        let mut scopes: Option<Scopes<'_>> = None;
        for decl in cx.nodes_of(PROPERTY_DECL) {
            if !has_modifier(decl, LATEINIT_KW) || !has_modifier(decl, PRIVATE_KW) || is_local(decl) {
                continue;
            }
            if !annotations(decl).is_empty() {
                continue;
            }
            let Some(name_node) = decl.child(NAME) else { continue };
            let name = text(name_node).trim_matches('`');
            let assigned = assigned.get_or_insert_with(|| assigned_names(cx));
            let referenced = referenced.get_or_insert_with(|| referenced_names(cx));
            if assigned.contains(name) || referenced.contains(name) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(var) = scopes.declared_by(decl) else { continue };
            if var.reads.is_empty() {
                continue;
            }
            cx.report(name_node, format!("`{name}` is read but never assigned, so reading it throws"))
                .note("assign it before the first read, or make it a nullable or initialized property")
                .emit();
        }
    }
}

/// The names that some assignment of the file writes, with any receiver.
fn assigned_names<'a>(cx: &Context<'a>) -> HashSet<&'a str> {
    cx.nodes_of(ASSIGNMENT)
        .filter_map(|n| operands(n).and_then(|(target, _)| target.last_token()))
        .map(|t| token_text(t).trim_matches('`'))
        .collect()
}

/// The names that callable references of the file name, as `::name` or `this::name`.
fn referenced_names<'a>(cx: &Context<'a>) -> HashSet<&'a str> {
    cx.nodes_of(CALLABLE_REF)
        .filter_map(tx0_syntax::SyntaxNode::last_token)
        .map(|t| token_text(t).trim_matches('`'))
        .collect()
}
