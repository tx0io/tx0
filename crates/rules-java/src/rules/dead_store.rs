use std::collections::BTreeMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_ir::{Def, Span, ValueId};
use tx0_java::kind::{ARG_LIST, CLASS_BODY, CLASS_LITERAL, LITERAL, NEW_EXPR, NULL_KW};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::flow::{Flow, Store, assignment_of, guarded_outside, is_literal, named_unused, node_at};
use super::info;
use crate::scope::{Scopes, VarKind};
use crate::syntax::{Call, unparen};

/// `total = compute(order); total = 0; return total;` computes a value that nothing ever
/// sees: the next assignment replaces it, or the method ends, on every path. Either the
/// work is wasted, or a later line uses the wrong variable or forgot to use this one.
///
/// The rule follows each method, constructor and lambda through the shared IR, in which a
/// local variable is a new value at each assignment, and reports an assignment whose value
/// nothing reads on any path: no later expression, no lambda or inner class, no `catch` or
/// `finally` block an exception can reach. A `finally` block that is lowered several times,
/// once for each way out of its `try`, is reported only when the value is dead in every
/// copy. Left alone are:
///
/// - initializers that are stand-ins, as `int count = 0;`, `String name = null;`,
///   `new StringBuilder()` or `List.of()`, before every branch assigns the variable, a
///   common way to keep the compiler content;
/// - `x = null;`, which lets go of an object for the garbage collector, and `x = T.class;`,
///   which loads a class early;
/// - variables never mentioned after their declaration, which is another rule's finding,
///   and names such as `ignored` or `unused` that say the value is dropped on purpose;
/// - assignments in the block of a `try` statement with a handler or a `finally` block to
///   a variable declared outside it, since an exception that does not come from a call can
///   reach the handler with that value;
/// - updates in a loop whose result only feeds the next round, which `loop-value-never-read`
///   reports.
pub(crate) struct DeadStore(RuleInfo);

impl DeadStore {
    pub(crate) fn new() -> Self {
        Self(info(
            "dead-store",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a value is assigned to a local variable, and every path overwrites it or ends before reading it",
        ))
    }
}

impl Default for DeadStore {
    fn default() -> Self {
        Self::new()
    }
}

/// A value of the IR defined by an instruction, or as the result of a call that ends a
/// block.
pub(crate) fn defined_values(body: &tx0_ir::Body) -> impl Iterator<Item = ValueId> + '_ {
    (0..body.values.len()).filter_map(move |i| {
        let value = ValueId(u32::try_from(i).ok()?);
        matches!(body.value(value).def, Def::Inst { .. } | Def::CallResult { .. }).then_some(value)
    })
}

impl Rule for DeadStore {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        let tree = cx.tree();
        let scopes = Scopes::of(cx);
        // For each span of a named value: whether every copy of it is a dead store.
        let mut stores: BTreeMap<Span, (bool, Vec<u8>)> = BTreeMap::new();
        for (body, facts) in flow.bodies() {
            let live = facts.live(body);
            let uses = facts.uses(body);
            for value in defined_values(body) {
                let Some(name) = body.value(value).name else { continue };
                let dead = !live[value.index()] && uses[value.index()] == 0;
                let name = body.symbol(name).as_bytes().to_vec();
                let entry = stores.entry(body.value(value).span).or_insert((true, name));
                entry.0 &= dead;
            }
        }
        let mut found = Vec::new();
        for (span, (dead, name)) in stores {
            if !dead {
                continue;
            }
            let Some(node) = node_at(tree, span) else { continue };
            let Some(store) = assignment_of(&scopes, node) else { continue };
            let var = store.var;
            if var.name.text() != name.as_slice()
                || !matches!(var.kind, VarKind::Local | VarKind::Parameter | VarKind::LambdaParameter)
                || named_unused(var.name.text())
                || scopes.references(var).next().is_none()
                || guarded_outside(store.node, &var)
            {
                continue;
            }
            let value = store.node.children().last();
            let placeholder = match store.store {
                Store::Declaration => value.is_some_and(is_default),
                Store::Plain => value.is_some_and(|v| is_null(v) || unparen(v).kind() == CLASS_LITERAL),
                Store::Compound | Store::Step => false,
            };
            if placeholder {
                continue;
            }
            found.push((store.node, String::from_utf8_lossy(var.name.text()).into_owned()));
        }
        found.sort_by_key(|(n, _)| n.id());
        found.dedup_by_key(|(n, _)| n.id());
        for (node, name) in found {
            cx.report(node, format!("the value assigned to `{name}` here is never read"))
                .note("every path from here assigns the variable again or leaves before reading it")
                .emit();
        }
    }
}

/// Whether an initializer is a stand-in value, as a variable gets before every branch
/// assigns it: a literal, `new T()` without arguments, or a static factory without
/// arguments such as `List.of()` or `Optional.empty()`.
fn is_default(init: SyntaxNode<'_>) -> bool {
    let init = unparen(init);
    if is_literal(init) {
        return true;
    }
    if init.kind() == NEW_EXPR {
        return init.child(CLASS_BODY).is_none()
            && init.child(ARG_LIST).is_none_or(|a| a.children().next().is_none());
    }
    Call::of(init).is_some_and(|c| {
        c.arg_count() == 0 && c.receiver.is_none_or(|r| r.text().first().is_some_and(u8::is_ascii_uppercase))
    })
}

/// Whether an expression is the literal `null`, as assigned to let go of an object.
fn is_null(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL && expr.first_token().is_some_and(|t| t.kind() == NULL_KW)
}
