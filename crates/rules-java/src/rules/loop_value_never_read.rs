use std::collections::BTreeMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_ir::Span;
use tx0_rule::{Context, Rule};

use super::dead_store::defined_values;
use super::flow::{Flow, assignment_of, guarded_outside, named_unused, node_at, reads_value};
use super::info;
use crate::scope::{Scopes, VarKind};
use crate::syntax::in_loop;

/// `int retries = 0; while (!done()) { retries++; work(); }` counts something that nothing
/// ever looks at: each pass computes the next value from the last one, and that is all
/// that reads it. A check of the counter is missing, or the variable is left over.
///
/// Reported is an update of a local variable inside a loop, `x++`, `x += n` or `x = f(x)`,
/// whose value the IR shows is only ever read by later updates of the same variable, and
/// never by anything else, on any path. The variable is named once, at its first such
/// update. Names such as `ignored` or `unused` are left alone, and so are updates in the
/// block of a `try` statement with a handler or a `finally` block to a variable declared
/// outside it.
pub(crate) struct LoopValueNeverRead(RuleInfo);

impl LoopValueNeverRead {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-value-never-read",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a variable is updated on each pass of a loop, but only its own updates ever read it",
        ))
    }
}

impl Default for LoopValueNeverRead {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopValueNeverRead {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        let tree = cx.tree();
        let scopes = Scopes::of(cx);
        // For each span of a named value: whether every copy is dead, and whether one
        // passes its value on to a later update.
        let mut values: BTreeMap<Span, (bool, bool, Vec<u8>)> = BTreeMap::new();
        for (body, facts) in flow.bodies() {
            let live = facts.live(body);
            let uses = facts.uses(body);
            for value in defined_values(body) {
                let Some(name) = body.value(value).name else { continue };
                let name = body.symbol(name).as_bytes().to_vec();
                let entry = values.entry(body.value(value).span).or_insert((true, false, name));
                entry.0 &= !live[value.index()];
                entry.1 |= uses[value.index()] > 0;
            }
        }
        let mut found = Vec::new();
        let mut seen = Vec::new();
        for (span, (dead, passed, name)) in values {
            if !dead || !passed {
                continue;
            }
            let Some(node) = node_at(tree, span) else { continue };
            let Some(store) = assignment_of(&scopes, node) else { continue };
            let var = store.var;
            if var.name.text() != name.as_slice()
                || store.store == super::flow::Store::Declaration
                || var.kind != VarKind::Local
                || named_unused(var.name.text())
                || !in_loop(store.node)
                || guarded_outside(store.node, &var)
                || seen.contains(&var.name.id())
            {
                continue;
            }
            // Something reads the variable besides its updates: a read the IR could not
            // follow, such as one in code it left opaque, keeps the finding back.
            let read_elsewhere = scopes.references(var).filter(|r| reads_value(*r)).any(|r| {
                let reference = r.text_range();
                !(store.node.text_range().start <= reference.start
                    && reference.end <= store.node.text_range().end)
            });
            if read_elsewhere && !self_update_only(&scopes, var) {
                continue;
            }
            seen.push(var.name.id());
            found.push((store.node, String::from_utf8_lossy(var.name.text()).into_owned()));
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, name) in found {
            cx.report(node, format!("`{name}` is updated here on each pass, but nothing else reads it"))
                .note("its value only feeds the next update of the same variable")
                .emit();
        }
    }
}

/// Whether every read of a variable is inside an assignment to the same variable, as in
/// `x = x * 2`.
fn self_update_only(scopes: &Scopes<'_>, var: crate::scope::Variable<'_>) -> bool {
    scopes
        .references(var)
        .filter(|r| reads_value(*r))
        .all(|r| assignment_of(scopes, r.parent()).is_some_and(|a| a.var == var))
}
