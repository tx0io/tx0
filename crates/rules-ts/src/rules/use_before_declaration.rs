use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    DECLARE_KW, IMPLEMENTS_CLAUSE, INTERFACE_DECL, NAME_REF, PROPERTY_DECL, TYPE_ALIAS_DECL, TYPE_QUERY,
    VAR_DECL,
};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::recovered;

/// `console.log(total); const total = 1;`: a `let`, `const` or class cannot be used before
/// its declaration has run. In that stretch, the temporal dead zone, any use throws a
/// `ReferenceError`, `typeof` included.
///
/// A use is reported when it comes before the end of the declaration in the text and runs
/// as part of the same function; uses inside functions defined earlier, which may run
/// later, are left alone, and so are uses in class field initializers, which run when an
/// instance is created, and uses of a name bound earlier in the same declaration, as
/// `const { width, height = width } = size`. Names in type positions, as `implements` and
/// interfaces, in `declare` declarations and in `.d.ts` files, where nothing runs, are
/// left alone too. Files with a `with` statement or syntax errors are skipped.
pub(crate) struct UseBeforeDeclaration(RuleInfo);

impl UseBeforeDeclaration {
    pub(crate) fn new() -> Self {
        Self(info(
            "use-before-declaration",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a `let`, `const` or class is used before its declaration runs, which throws",
        ))
    }
}

impl Default for UseBeforeDeclaration {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UseBeforeDeclaration {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NAME_REF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.tree().errors().is_empty() || cx.text().contains("with (") || cx.path().ends_with(".d.ts") {
            return;
        }
        let mut scopes = None;
        for name in cx.nodes_of(NAME_REF) {
            let Some(token) = name.first_token() else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if !scopes.before_initialization(token) {
                continue;
            }
            let type_or_ambient = name.ancestors().any(|a| {
                [TYPE_QUERY, PROPERTY_DECL, IMPLEMENTS_CLAUSE, INTERFACE_DECL, TYPE_ALIAS_DECL]
                    .contains(&a.kind())
                    || a.child_token(DECLARE_KW).is_some()
            });
            if type_or_ambient {
                continue;
            }
            if earlier_in_same_declaration(scopes, name) || recovered(name) {
                continue;
            }
            let shown = crate::syntax::token_str(token);
            cx.report(name, format!("`{shown}` is used before its declaration runs, which throws")).emit();
        }
    }
}

/// Whether a name refers to a variable bound earlier in the same variable declaration,
/// which is initialized by the time a later default value or initializer runs.
fn earlier_in_same_declaration(scopes: &Scopes<'_>, name: SyntaxNode<'_>) -> bool {
    let Target::Variable(var) = scopes.resolve(name) else { return false };
    let Some(decl) = name.ancestors().find(|a| a.kind() == VAR_DECL) else { return false };
    let at = name.text_range().start;
    scopes
        .bindings(var)
        .any(|b| b.name.text_range().start < at && b.name.parent().ancestors().any(|a| a == decl))
}
