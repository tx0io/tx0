use std::collections::BTreeMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_ir::{BlockId, Def, Span, ValueId};
use tx0_java::kind::{DECLARATOR, FOREACH_STMT, LOCAL_VAR_DECL, NAME, PARAM};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::flow::{Flow, named_unused, node_at, reads_value};
use super::info;
use crate::scope::{Scopes, Variable};

/// `void resize(int width) { width = DEFAULT_WIDTH; ... }` throws away what the caller
/// passed before anything looks at it. Either the parameter is pointless, or the
/// assignment was meant for a field or another variable. The same holds for the variable
/// of an enhanced `for` loop that the body assigns before it reads it: the element is
/// skipped.
///
/// Reported is a parameter of a method, constructor or lambda, or the variable of an
/// enhanced `for`, that the body assigns and whose first value the IR shows nothing reads
/// on any path. Names such as `ignored` or `unused` are left alone.
pub(crate) struct ParameterOverwritten(RuleInfo);

impl ParameterOverwritten {
    pub(crate) fn new() -> Self {
        Self(info(
            "parameter-overwritten-unread",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a parameter or loop variable is assigned before the value it came with is read",
        ))
    }
}

impl Default for ParameterOverwritten {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ParameterOverwritten {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        let tree = cx.tree();
        let scopes = Scopes::of(cx);
        let mut incoming: BTreeMap<Span, bool> = BTreeMap::new();
        for (body, facts) in flow.bodies() {
            let live = facts.live(body);
            let uses = facts.uses(body);
            let params = body.params.len();
            for i in 0..body.values.len() {
                let Ok(index) = u32::try_from(i) else { break };
                let value = ValueId(index);
                let info = body.value(value);
                let first = match info.def {
                    Def::Param { block, index } => block == BlockId::ENTRY && (index as usize) < params,
                    Def::Inst { .. } => info.name.is_some(),
                    Def::CallResult { .. } => false,
                };
                if first {
                    *incoming.entry(info.span).or_insert(true) &= !live[i] && uses[i] == 0;
                }
            }
        }
        let mut found = Vec::new();
        for (span, dead) in incoming {
            if !dead {
                continue;
            }
            let Some(node) = node_at(tree, span) else { continue };
            let Some(name) = declared_name(node) else { continue };
            let Some(var) = variable(&scopes, name) else { continue };
            if named_unused(name.text()) || !scopes.references(var).any(|r| !reads_value(r)) {
                continue;
            }
            found.push(name);
        }
        for name in found {
            let text = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(name, format!("the value `{text}` comes with is replaced before anything reads it"))
                .emit();
        }
    }
}

/// The `NAME` a parameter or the variable of an enhanced `for` declares, when the node is
/// that parameter or declaration.
fn declared_name(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if node.kind() == PARAM {
        return node.child(NAME);
    }
    if node.kind() == LOCAL_VAR_DECL && node.parent().is_some_and(|p| p.kind() == FOREACH_STMT) {
        return node.child(DECLARATOR)?.child(NAME);
    }
    None
}

fn variable<'a>(scopes: &Scopes<'a>, name: SyntaxNode<'_>) -> Option<Variable<'a>> {
    let token = name.first_token()?;
    scopes.variables().find(|v| v.name.id() == token.id())
}
