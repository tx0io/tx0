use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    BINDING_ELEMENT, CLASS_EXPR, DECLARE_KW, DOT3, EXPORT_KW, FUNCTION_EXPR, OBJECT_PATTERN, VAR_DECL,
};

use super::info;
use crate::scope::{Access, BindingKind, ScopeKind, Scopes};
use crate::syntax::{token_span, token_str};

/// `const total = sum(items);` with `total` never read: a local variable, function or
/// class that nothing uses is dead code. Either it is left over, or the code that was meant
/// to use it is missing, as when a result is computed and then the wrong variable is
/// returned.
///
/// Reported are `let`, `const`, `var`, function and class declarations inside functions
/// and blocks whose name is never read, only declared or assigned. Declarations at the top
/// level of a file are left alone, since scripts share them with other files, and so are
/// names starting with `_`, names with `declare` or `export`, and names bound next to a
/// rest element in an object pattern, as `const { id, ...rest } = user`, which leave `id`
/// out of `rest` on purpose. The names of function and class expressions, which only
/// the expression itself can see, are left alone too. Files with syntax errors or a `with` statement are skipped.
pub(crate) struct UnusedLocal(RuleInfo);

impl UnusedLocal {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-local",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a local variable, function or class is declared but never read",
        ))
    }
}

impl Default for UnusedLocal {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedLocal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.tree().errors().is_empty() || cx.text().contains("with (") || cx.text().contains("eval(") {
            return;
        }
        let scopes = Scopes::of(cx);
        let queried = crate::syntax::type_query_names(cx);
        let mut unused = Vec::new();
        for var in scopes.variables() {
            if matches!(var.scope.kind, ScopeKind::File | ScopeKind::Namespace | ScopeKind::Class) {
                continue;
            }
            let mut bindings = scopes.bindings(var);
            let (Some(binding), None) = (bindings.next(), bindings.next()) else { continue };
            if !matches!(
                binding.kind,
                BindingKind::Var
                    | BindingKind::Let
                    | BindingKind::Const
                    | BindingKind::Function
                    | BindingKind::Class
            ) {
                continue;
            }
            let name = token_str(binding.name);
            let expression = [FUNCTION_EXPR, CLASS_EXPR].contains(&binding.node.kind());
            if name.starts_with('_')
                || expression
                || exported_or_declared(binding.node)
                || beside_rest(binding.name.parent())
                || queried.binary_search(&binding.name.text()).is_ok()
            {
                continue;
            }
            if scopes.references(var).any(|r| r.access == Access::Read || r.access == Access::ReadWrite) {
                continue;
            }
            unused.push((binding.name, binding.node));
        }
        for (name, node) in unused {
            cx.report_span(
                token_span(name),
                crate::symbol(node),
                format!("`{}` is never read", token_str(name)),
            )
            .emit();
        }
    }
}

fn exported_or_declared(node: SyntaxNode<'_>) -> bool {
    let decl = if node.kind() == tx0_ts::kind::DECLARATOR {
        node.parent().filter(|d| d.kind() == VAR_DECL)
    } else {
        Some(node)
    };
    decl.is_some_and(|d| d.child_token(EXPORT_KW).is_some() || d.child_token(DECLARE_KW).is_some())
}

/// Whether a name is bound in an object pattern that also has a rest element.
fn beside_rest(name: SyntaxNode<'_>) -> bool {
    name.ancestors()
        .take_while(|a| [BINDING_ELEMENT, OBJECT_PATTERN, tx0_ts::kind::NAME].contains(&a.kind()))
        .any(|a| {
            a.kind() == OBJECT_PATTERN
                && a.children().any(|e| e.kind() == BINDING_ELEMENT && e.child_token(DOT3).is_some())
        })
}
