use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ARG_LIST, CALL_EXPR, CLASS_DEF, DECORATOR, EXPR_STMT, IDENT, NAME, TRY_STMT, WITH_STMT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::{one_line, unparen};

/// `ValueError("negative")` on a line of its own: the exception is created and dropped,
/// and nothing is raised. `raise` was left out.
///
/// The class must be a builtin exception, or a class of this file, without decorators,
/// that derives from one, directly or through other such classes. A name the file binds
/// in any other way, or imports, is left alone, since it may be a function of the same
/// name. So is a statement directly in the body of a `with` or `try` statement, where
/// tests create exceptions with bad arguments to check that this fails.
pub(crate) struct UnraisedException(RuleInfo);

impl UnraisedException {
    pub(crate) fn new() -> Self {
        Self(info(
            "unraised-exception",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an exception object is built as a statement of its own and thrown away",
        ))
    }
}

impl Default for UnraisedException {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnraisedException {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        // A name refers to an exception class only if it is spelled like a builtin one or
        // like a class that the file defines.
        let mut classes: Option<Vec<&[u8]>> = None;
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = stmt.first_child().map(unparen).filter(|c| c.kind() == CALL_EXPR) else {
                continue;
            };
            let Some(class) = call.first_child().filter(|c| c.kind() == NAME) else { continue };
            let compound = stmt.parent().and_then(SyntaxNode::parent);
            if compound.is_some_and(|c| c.kind() == WITH_STMT || c.kind() == TRY_STMT) {
                continue;
            }
            let spelled = class.text();
            if !builtin_exception(&String::from_utf8_lossy(spelled)) {
                let classes = classes.get_or_insert_with(|| {
                    let mut names: Vec<&[u8]> = cx
                        .nodes_of(CLASS_DEF)
                        .filter_map(|c| c.child_token(IDENT))
                        .map(tx0_syntax::SyntaxToken::text)
                        .collect();
                    names.sort_unstable();
                    names
                });
                if classes.binary_search(&spelled).is_err() {
                    continue;
                }
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if !is_exception(scopes, class, 0) {
                continue;
            }
            let name = one_line(cx, class);
            cx.report(call, format!("this `{name}` is created but not raised"))
                .note("an exception has an effect only when it is raised")
                .emit();
        }
    }
}

/// How many classes of the file deriving from each other are followed.
const DEPTH: u32 = 16;

/// Whether a name refers to a builtin exception or to a class of this file that derives
/// from one.
fn is_exception(scopes: &Scopes<'_>, name: SyntaxNode<'_>, depth: u32) -> bool {
    match scopes.resolve(name) {
        Target::Builtin(builtin) => builtin_exception(builtin),
        Target::Variable(var) if depth < DEPTH => {
            let mut bindings = scopes.bindings(var);
            let (Some(binding), None) = (bindings.next(), bindings.next()) else { return false };
            let class = binding.node;
            if binding.kind != BindingKind::Class
                || class.kind() != CLASS_DEF
                || class.children().any(|c| c.kind() == DECORATOR)
            {
                return false;
            }
            let bases = class.child(ARG_LIST).map(|a| a.children().collect::<Vec<_>>()).unwrap_or_default();
            bases.iter().any(|b| b.kind() == NAME && is_exception(scopes, *b, depth + 1))
        }
        _ => false,
    }
}

fn builtin_exception(name: &str) -> bool {
    name.ends_with("Error")
        || name.ends_with("Exception")
        || name.ends_with("Warning")
        || [
            "BaseExceptionGroup",
            "ExceptionGroup",
            "GeneratorExit",
            "KeyboardInterrupt",
            "StopAsyncIteration",
            "StopIteration",
            "SystemExit",
        ]
        .contains(&name)
}
