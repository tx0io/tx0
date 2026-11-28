use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    CALL_EXPR, CLASS_DECL, DECORATOR, EXPR_STMT, EXTENDS_CLAUSE, HERITAGE_TYPE, NAME_REF, NEW_EXPR,
};

use super::info;
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::{one_line, recovered, unparen};

/// `new Error("negative");` on a line of its own: the error is created and dropped, and
/// nothing is thrown. `throw` was left out.
///
/// The class must be one of the global error classes, such as `Error` or `TypeError`,
/// called with or without `new`, or a class of this file, without decorators, that extends
/// one, directly or through other such classes, created with `new`. Names the file imports
/// or declares in any other way are left alone.
pub(crate) struct UnthrownError(RuleInfo);

impl UnthrownError {
    pub(crate) fn new() -> Self {
        Self(info(
            "unthrown-error",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an error is created and dropped instead of thrown",
        ))
    }
}

impl Default for UnthrownError {
    fn default() -> Self {
        Self::new()
    }
}

/// The error classes every JavaScript environment provides.
const ERRORS: [&str; 8] = [
    "AggregateError",
    "Error",
    "EvalError",
    "RangeError",
    "ReferenceError",
    "SyntaxError",
    "TypeError",
    "URIError",
];

impl Rule for UnthrownError {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(expr) = stmt.first_child().map(unparen) else { continue };
            let constructed = expr.kind() == NEW_EXPR;
            if !constructed && expr.kind() != CALL_EXPR {
                continue;
            }
            let Some(class) = expr.first_child().map(unparen).filter(|c| c.kind() == NAME_REF) else {
                continue;
            };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let known = match scopes.resolve(class) {
                Target::Global(name) => ERRORS.contains(&name),
                Target::Variable(_) => constructed && extends_error(scopes, class, 0),
                Target::Unknown => false,
            };
            if !known || recovered(stmt) {
                continue;
            }
            let name = one_line(cx, class);
            cx.report(expr, format!("this `{name}` is created but not thrown"))
                .note("an error has an effect only when it is thrown")
                .emit();
        }
    }
}

/// How many classes of the file extending each other are followed.
const DEPTH: u32 = 16;

/// Whether a name refers to a class of this file that extends a global error class.
fn extends_error(scopes: &Scopes<'_>, name: SyntaxNode<'_>, depth: u32) -> bool {
    let Target::Variable(var) = scopes.resolve(name) else { return false };
    let mut bindings = scopes.bindings(var);
    let (Some(binding), None) = (bindings.next(), bindings.next()) else { return false };
    let class = binding.node;
    if binding.kind != BindingKind::Class
        || class.kind() != CLASS_DECL
        || class.children().any(|c| c.kind() == DECORATOR)
        || depth >= DEPTH
    {
        return false;
    }
    let Some(parent) = class
        .child(EXTENDS_CLAUSE)
        .and_then(|e| e.child(HERITAGE_TYPE))
        .and_then(SyntaxNode::first_child)
        .filter(|n| n.kind() == NAME_REF)
    else {
        return false;
    };
    match scopes.resolve(parent) {
        Target::Global(global) => ERRORS.contains(&global),
        Target::Variable(_) => extends_error(scopes, parent, depth + 1),
        Target::Unknown => false,
    }
}
