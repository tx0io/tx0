use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{DELETE_KW, INDEX_EXPR, MEMBER_EXPR, NAMESPACE_IMPORT, PREFIX_EXPR};

use super::info;
use crate::scope::{Access, Binding, BindingKind, Reference, Scopes, access, writes_to};
use crate::syntax::{one_line, token_span, token_str};

/// `const limit = 10; ... limit = 20;` or `import { count } from "./state"; count += 1;`:
/// constants and the bindings an ES module imports cannot be changed, and assigning to
/// either throws a `TypeError` when the line runs. TypeScript rejects both when compiling;
/// in JavaScript they show only at run time.
///
/// Plain and compound assignments, increments and destructuring assignments count. So do
/// `using` declarations, TypeScript's `import x = ...` aliases, and writes to a member of a
/// namespace import, as `config.debug = true` after `import * as config`, whose members
/// are read-only as well.
pub(crate) struct ReadOnlyAssign(RuleInfo);

impl ReadOnlyAssign {
    pub(crate) fn new() -> Self {
        Self(info(
            "read-only-assign",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a constant or an imported binding is assigned, which throws when it runs",
        ))
    }
}

impl Default for ReadOnlyAssign {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReadOnlyAssign {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let kinds = [BindingKind::Const, BindingKind::Using, BindingKind::Import];
        for (binding, reference) in writes_to(&scopes, &kinds) {
            let name = token_str(reference.token);
            let (what, label) = if binding.kind == BindingKind::Import {
                ("imported", "imported here")
            } else {
                ("a constant", "declared here")
            };
            let symbol = crate::symbol(reference.token.parent());
            cx.report_span(
                token_span(reference.token),
                symbol,
                format!("`{name}` is {what} and cannot be assigned"),
            )
            .label(binding.node, label)
            .emit();
        }
        for (binding, reference) in namespace_member_writes(&scopes) {
            let member = reference.token.parent().parent().expect("a member access");
            let shown = one_line(cx, member);
            cx.report(member, format!("`{shown}` belongs to an imported namespace and cannot be assigned"))
                .label(binding.node, "imported here")
                .emit();
        }
    }
}

/// The reads of namespace imports whose member is the target of an assignment, an
/// increment or `delete`.
fn namespace_member_writes<'a>(scopes: &Scopes<'a>) -> Vec<(Binding<'a>, Reference<'a>)> {
    let mut out = Vec::new();
    if !scopes.tree().errors().is_empty() {
        return out;
    }
    for var in scopes.variables() {
        let mut bindings = scopes.bindings(var);
        let (Some(binding), None) = (bindings.next(), bindings.next()) else { continue };
        if binding.kind != BindingKind::Import || binding.node.kind() != NAMESPACE_IMPORT {
            continue;
        }
        for reference in scopes.references(var).filter(|r| r.access == Access::Read) {
            let name = reference.token.parent();
            let Some(member) = name.parent().filter(|m| {
                (m.kind() == MEMBER_EXPR || m.kind() == INDEX_EXPR) && m.first_child() == Some(name)
            }) else {
                continue;
            };
            let deleted = member
                .parent()
                .is_some_and(|p| p.kind() == PREFIX_EXPR && p.child_token(DELETE_KW).is_some());
            if deleted || access(member).writes() {
                out.push((binding, reference));
            }
        }
    }
    out
}
