use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, FUNCTION_DEF, NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::Args;
use crate::defs::{Params, class_of, decorators, has_default};
use crate::scope::{BindingKind, Scopes, Target};

/// `resize(image, 640, 480, True)` where `def resize(image, width, height):` is defined in
/// the same file: a call that passes more positional arguments than the function takes,
/// leaves out a required one, names a parameter that does not exist, or gives one
/// parameter twice raises `TypeError` when it runs.
///
/// Only calls by name of functions defined once in the file, without decorators and not
/// as methods, are checked, so the signature is known. Calls that unpack `*args` or
/// `**kwargs` are checked only for what does not depend on them.
pub(crate) struct CallArgumentsMismatch(RuleInfo);

impl CallArgumentsMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "call-arguments-mismatch",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a call does not fit the parameters of a function defined in the same file",
        ))
    }
}

impl Default for CallArgumentsMismatch {
    fn default() -> Self {
        Self::new()
    }
}

/// The function a callee refers to, if it is a plain function bound once in this file.
fn known_function<'a>(scopes: &Scopes<'a>, callee: SyntaxNode<'_>) -> Option<SyntaxNode<'a>> {
    if callee.kind() != NAME {
        return None;
    }
    let Target::Variable(var) = scopes.resolve(callee) else { return None };
    let mut bindings = scopes.bindings(var);
    let (Some(binding), None) = (bindings.next(), bindings.next()) else { return None };
    let def = binding.node;
    (binding.kind == BindingKind::Function
        && def.kind() == FUNCTION_DEF
        && decorators(def).next().is_none()
        && class_of(def).is_none())
    .then_some(def)
}

/// What is wrong with calling a function with these arguments, if anything.
fn problem(params: &Params<'_>, args: &Args<'_>) -> Option<String> {
    let names: Vec<&[u8]> =
        params.positional.iter().chain(&params.keyword_only).map(|p| param_name(*p)).collect();
    let given = args.positional.len();
    let takes = params.positional.len();
    if given > takes && params.star.is_none() {
        return Some(format!(
            "this call passes {given} positional arguments, but the function takes {takes}"
        ));
    }
    for (name, _) in &args.keywords {
        let shown = String::from_utf8_lossy(name);
        match params.positional.iter().position(|p| param_name(*p) == *name) {
            Some(at) if at < given => {
                return Some(format!("`{shown}` is given both by position and by keyword"));
            }
            None if !names.contains(name) && params.double_star.is_none() => {
                return Some(format!("the function has no parameter `{shown}`"));
            }
            _ => {}
        }
    }
    if args.unpacked {
        return None;
    }
    let missing = params
        .positional
        .iter()
        .enumerate()
        .skip(given)
        .chain(params.keyword_only.iter().enumerate().map(|(i, p)| (usize::MAX - i, p)))
        .find(|(_, p)| {
            !has_default(**p) && args.keyword(&String::from_utf8_lossy(param_name(**p))).is_none()
        });
    missing.map(|(_, p)| {
        format!("this call leaves out the required argument `{}`", String::from_utf8_lossy(param_name(*p)))
    })
}

fn param_name(param: SyntaxNode<'_>) -> &[u8] {
    param.child_token(tx0_python::kind::IDENT).map_or(b"", |t| t.text())
}

impl Rule for CallArgumentsMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.nodes_of(FUNCTION_DEF).len() == 0 {
            return;
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(callee) = call.first_child().filter(|c| c.kind() == NAME) else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(def) = known_function(scopes, callee) else { continue };
            let (Some(params), Some(args)) = (Params::of(def), Args::of(call)) else { continue };
            if let Some(message) = problem(&params, &args) {
                let name = String::from_utf8_lossy(callee.text()).into_owned();
                cx.report(call, format!("calling `{name}`: {message}"))
                    .label(def.child(tx0_python::kind::PARAMETERS).unwrap_or(def), "the parameters")
                    .emit();
            }
        }
    }
}
