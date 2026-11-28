use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    CLASS_DECL, DECLARE_KW, DECORATOR, IMPLEMENTS_CLAUSE, INTERFACE_DECL, NAME, NAME_REF, OBJECT_TYPE, PARAM,
    PARAM_LIST, PROPERTY_DECL, TYPE_ALIAS_DECL, TYPE_ANNOTATION, TYPE_ARGS, TYPE_QUERY, VAR_DECL,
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
/// left alone too, and so is a class named in its own decorators, which run once it
/// exists. Files with a `with` statement or syntax errors are skipped.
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
                [
                    TYPE_QUERY,
                    PROPERTY_DECL,
                    IMPLEMENTS_CLAUSE,
                    INTERFACE_DECL,
                    TYPE_ALIAS_DECL,
                    TYPE_ANNOTATION,
                    TYPE_ARGS,
                    OBJECT_TYPE,
                ]
                .contains(&a.kind())
                    || a.child_token(DECLARE_KW).is_some()
            });
            if type_or_ambient {
                continue;
            }
            if earlier_in_same_declaration(scopes, name)
                || decorates_itself(name)
                || body_name_in_parameter(scopes, name)
                || recovered(name)
            {
                continue;
            }
            let shown = crate::syntax::token_str(token);
            cx.report(name, format!("`{shown}` is used before its declaration runs, which throws")).emit();
        }
    }
}

/// Whether a name is the class whose decorator it is in, as `useExisting: Widget` in the
/// `@Component` of `Widget`. The decorators of a class are applied once the class exists.
fn decorates_itself(name: SyntaxNode<'_>) -> bool {
    let Some(class) = name
        .ancestors()
        .find(|a| a.kind() == DECORATOR)
        .and_then(tx0_syntax::SyntaxNode::parent)
        .filter(|c| c.kind() == CLASS_DECL)
    else {
        return false;
    };
    class.children().find(|c| c.kind() == NAME).is_some_and(|n| n.text() == name.text())
}

/// Whether a name in a parameter list resolves to a variable declared in the function's
/// body, which the parameters cannot see: `([coord = uv()]) => { const uv = ... }` calls
/// the `uv` of the enclosing scope.
fn body_name_in_parameter(scopes: &Scopes<'_>, name: SyntaxNode<'_>) -> bool {
    let Some(list) = name.ancestors().find(|a| a.kind() == PARAM).and_then(tx0_syntax::SyntaxNode::parent)
    else {
        return false;
    };
    if list.kind() != PARAM_LIST {
        return false;
    }
    let Some(function) = list.parent() else { return false };
    let Target::Variable(var) = scopes.resolve(name) else { return false };
    let (body_start, end) = (list.text_range().end, function.text_range().end);
    scopes.bindings(var).any(|b| {
        let at = b.name.text_range().start;
        at >= body_start && at < end
    })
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
