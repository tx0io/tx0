use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{METHOD_CALL, METHOD_DECL, NAME_REF, THIS_EXPR};

use crate::decl;
use crate::syntax::{Call, unparen};

/// `resize(height, width)` on `void resize(int width, int height)` compiles because both
/// are `int`, and swaps the two. When every argument is named after a parameter, a
/// different order is almost always a mistake.
///
/// Reported is a call, without receiver or on `this`, of a method declared once in the
/// same class with at least two parameters, whose arguments are simple names that are a
/// reordering of the parameter names.
pub(crate) struct SwappedArguments(RuleInfo);

impl SwappedArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "swapped-arguments",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "the arguments of a call are variables named like the method's parameters, but in a different order",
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
        let mut found = Vec::new();
        for call_node in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(call_node) else { continue };
            if call.arg_count() < 2
                || !call.receiver.is_none_or(|r| r.kind() == THIS_EXPR && r.first_child().is_none())
            {
                continue;
            }
            let args: Option<Vec<&[u8]>> =
                call.arguments().map(unparen).map(|a| (a.kind() == NAME_REF).then(|| a.text())).collect();
            let Some(args) = args else { continue };
            let Some(class) = crate::scope::this_class(call_node) else { continue };
            let mut methods = decl::members(class)
                .filter(|m| m.kind() == METHOD_DECL && decl::name(*m) == Some(call.name.text()));
            let (Some(method), None) = (methods.next(), methods.next()) else { continue };
            let params: Vec<&[u8]> = decl::parameters(method).iter().filter_map(|p| decl::name(*p)).collect();
            if params.len() != args.len() || params == args {
                continue;
            }
            let mut sorted_params = params.clone();
            let mut sorted_args = args.clone();
            sorted_params.sort_unstable();
            sorted_args.sort_unstable();
            let distinct = sorted_params.windows(2).all(|w| w[0] != w[1]);
            if distinct && sorted_params == sorted_args {
                found.push(call_node);
            }
        }
        for node in found {
            cx.report(node, "these arguments are named like the parameters but passed in another order")
                .emit();
        }
    }
}
