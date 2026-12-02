use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_java::kind::{
    CLASS_BODY, CLASS_TYPE, DECLARATOR, EQ, FIELD_DECL, LOCAL_VAR_DECL, NEW_EXPR, TYPE_ARGS,
};
use tx0_rule::{Context, ProjectFile, Rule, Triggers, replace};
use tx0_syntax::{Element, SyntaxNode};

use super::info;
use crate::scope::type_child;
use crate::syntax::{recovered, same_tokens};

/// `List<String> names = new ArrayList<String>();` repeats the type arguments, which the
/// compiler infers from the declared type when they are left out: `new ArrayList<>()`.
///
/// Reported are instance creations that initialize a field or local variable whose
/// declared type ends in the same type arguments. Anonymous classes are left alone. The
/// fix writes the diamond, which infers the same arguments.
///
/// Not reported where the build file names a Java before 7.
pub(crate) struct Diamond(RuleInfo);

impl Diamond {
    pub(crate) fn new() -> Self {
        Self(info(
            "diamond",
            Tier::All,
            Level::Warning,
            &["style"],
            "the type arguments of an instance creation repeat those of the declared type",
        ))
    }
}

impl Default for Diamond {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for Diamond {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DECLARATOR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::before(cx, 7) {
            return;
        }
        for declarator in cx.nodes_of(DECLARATOR) {
            let Some(holder) =
                declarator.parent().filter(|p| p.kind() == FIELD_DECL || p.kind() == LOCAL_VAR_DECL)
            else {
                continue;
            };
            let Some(declared) = type_child(holder).filter(|t| t.kind() == CLASS_TYPE) else { continue };
            let Some(value) = initializer(declarator).filter(|v| v.kind() == NEW_EXPR) else { continue };
            if value.child(CLASS_BODY).is_some() || recovered(value) {
                continue;
            }
            let Some(created) = value.child(CLASS_TYPE) else { continue };
            let (Some(wanted), Some(given)) = (last_type_args(declared), last_type_args(created)) else {
                continue;
            };
            if given.first_child().is_none() || !same_tokens(wanted, given) {
                continue;
            }
            let arguments = cx.text_of(given).split_whitespace().collect::<Vec<_>>().join(" ");
            cx.report(given, format!("the type arguments `{arguments}` can be inferred"))
                .fix(Applicability::Safe, "use `<>`", vec![replace(given, "<>")])
                .emit();
        }
    }
}

/// The value after `=` in a declarator.
fn initializer(declarator: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut after_eq = false;
    declarator.elements().find_map(|e| match e {
        Element::Token(t) if t.kind() == EQ => {
            after_eq = true;
            None
        }
        Element::Node(n) if after_eq => Some(n),
        _ => None,
    })
}

/// The type arguments of a class type, if they come after its last name.
fn last_type_args(ty: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    match ty.elements().last()? {
        Element::Node(n) if n.kind() == TYPE_ARGS => Some(n),
        _ => None,
    }
}
