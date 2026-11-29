use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, COMPOSITE_LIT, NAME, POINTER_TYPE};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Decl, DeclKind, Scopes, Target};
use crate::syntax::{arguments, called, enclosing_function, is_nil, may_change, unparen};

/// `var e *PathError; errors.As(err, e)`: `errors.As` stores the error it finds through
/// its second argument, which must be a non-nil pointer to a variable. Given `nil`, a nil
/// pointer or a value that is not a pointer, it panics. The pointer to the variable,
/// `&e`, was meant.
///
/// Reported are the literal `nil`, a composite literal without `&`, and a local variable
/// declared as `var e *T` without a value that the function never assigns or takes the
/// address of, so it is still nil. `errors` is resolved through the imports of the file.
pub(crate) struct ErrorsAsTarget(RuleInfo);

impl ErrorsAsTarget {
    pub(crate) fn new() -> Self {
        Self(info(
            "errors-as-target",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`errors.As` is given a target that is nil or not a pointer, and panics",
        ))
    }
}

impl Default for ErrorsAsTarget {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErrorsAsTarget {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["errors"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"errors") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"errors", b"As")) {
                continue;
            }
            let args = arguments(call);
            let [_, target] = args.as_slice() else { continue };
            let target = unparen(*target);
            let problem = if is_nil(&scopes, target) {
                "nil"
            } else if target.kind() == COMPOSITE_LIT {
                "not a pointer"
            } else if target.kind() == NAME && still_nil(&scopes, target) {
                "a nil pointer"
            } else {
                continue;
            };
            let text = cx.text_of(target).to_owned();
            cx.report(target, format!("the target `{text}` of `errors.As` is {problem}, so the call panics"))
                .note("pass a pointer to the variable that should receive the error, as in `&e`")
                .emit();
        }
    }
}

/// Whether a name refers to a local pointer variable that is declared without a value
/// and never assigned in its function.
fn still_nil(scopes: &Scopes<'_>, name: tx0_syntax::SyntaxNode<'_>) -> bool {
    let Target::Decl(Decl {
        kind: DeclKind::Var, node, ty: Some(ty), value: None, package_level: false, ..
    }) = scopes.resolve(name)
    else {
        return false;
    };
    if ty.kind() != POINTER_TYPE || node.child(tx0_go::kind::EXPR_LIST).is_some() {
        return false;
    }
    enclosing_function(node).is_some_and(|f| !may_change(f, name.text()))
}
