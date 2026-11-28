use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NAME, NAME_REF, PARAM, PARAM_LIST};

use super::info;
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::{arguments, callee, unparen};

/// `move(to, from)` for a function declared `move(from, to)` passes each value to the
/// other parameter. When the arguments are variables with exactly the names of two
/// parameters, swapped, the order is almost certainly wrong.
///
/// Reported are calls of functions declared in the file where two arguments are names
/// equal to the names of the parameters at each other's positions.
pub(crate) struct SwappedArguments(RuleInfo);

impl SwappedArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "swapped-arguments",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a function of this file is called with two arguments named after its parameters, in the opposite order",
        ))
    }
}

impl Default for SwappedArguments {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwappedArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = callee(call).filter(|c| c.kind() == NAME_REF) else { continue };
            let args = arguments(call);
            if args.len() < 2 {
                continue;
            }
            let Target::Variable(var) = scopes.resolve(target) else { continue };
            let Some(function) =
                scopes.bindings(var).find(|b| b.kind == BindingKind::Function).map(|b| b.node)
            else {
                continue;
            };
            let Some(list) = function.child(PARAM_LIST) else { continue };
            let params: Vec<Option<&[u8]>> = list
                .children()
                .filter(|p| p.kind() == PARAM)
                .map(|p| p.child(NAME).map(tx0_syntax::SyntaxNode::text))
                .collect();
            let names: Vec<Option<&[u8]>> = args
                .iter()
                .map(|a| Some(unparen(*a)).filter(|a| a.kind() == NAME_REF).map(tx0_syntax::SyntaxNode::text))
                .collect();
            let mut swapped = None;
            for i in 0..names.len().min(params.len()) {
                for j in i + 1..names.len().min(params.len()) {
                    if let (Some(a), Some(b), Some(p), Some(q)) = (names[i], names[j], params[i], params[j])
                        && a == q
                        && b == p
                        && a != b
                    {
                        swapped = Some((
                            String::from_utf8_lossy(p).into_owned(),
                            String::from_utf8_lossy(q).into_owned(),
                        ));
                    }
                }
            }
            if let Some((p, q)) = swapped {
                cx.report(
                    call,
                    format!("`{q}` and `{p}` are passed in the opposite order of the parameters"),
                )
                .emit();
            }
        }
    }
}
