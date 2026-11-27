use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxNode, SyntaxToken};
use tx0_ts::kind::{
    ARRAY_PATTERN, BINDING_ELEMENT, CALL_EXPR, DECLARATOR, DECLARE_KW, EQ, FOR_IN_STMT, FOR_OF_STMT, LET_KW,
    NAME, NAME_REF, OBJECT_PATTERN, VAR_DECL, WITH_STMT,
};

use super::info;
use crate::scope::{Scopes, Target};

/// `let total = items.length` that is never assigned again can be `const`, which tells the
/// reader that the name keeps its value and lets tools rely on it.
///
/// A declaration is reported when every variable it declares has a value from the start
/// and is never assigned again, by `=`, a compound assignment, `++`, `--` or a
/// destructuring target, anywhere in the file. A `for-in` or `for-of` head counts as
/// giving a value. Files with a `with` statement or a call of `eval` can assign variables
/// in ways that cannot be seen and are left alone, and so are files with syntax errors,
/// where an assignment may be hidden in what the parser could not read. Turning `let`
/// into `const` keeps what JavaScript code does; in TypeScript a `const` can get a
/// narrower type, so the fix is offered as unsafe there.
pub(crate) struct PreferConst(RuleInfo);

impl PreferConst {
    pub(crate) fn new() -> Self {
        Self(info(
            "prefer-const",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a variable declared with `let` is never assigned again",
        ))
    }
}

impl Default for PreferConst {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PreferConst {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let root = tree.root();
        let hidden = root.descendants().any(|n| {
            n.kind() == WITH_STMT
                || (n.kind() == CALL_EXPR
                    && n.first_child().is_some_and(|c| c.kind() == NAME_REF && c.text() == b"eval"))
        });
        if hidden || !tree.errors().is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        let applicability =
            if tree.language().name == "javascript" { Applicability::Safe } else { Applicability::Unsafe };
        for decl in root.descendants().filter(|n| n.kind() == VAR_DECL) {
            let Some(keyword) = decl.child_token(LET_KW) else { continue };
            if decl.child_token(DECLARE_KW).is_some() {
                continue;
            }
            let Some(names) = constant_names(&scopes, decl) else { continue };
            let list: Vec<String> =
                names.iter().map(|n| format!("`{}`", String::from_utf8_lossy(n.text()))).collect();
            let message = match list.as_slice() {
                [one] => format!("{one} is never assigned again; declare it with `const`"),
                [rest @ .., final_name] => format!(
                    "{} and {final_name} are never assigned again; declare them with `const`",
                    rest.join(", ")
                ),
                [] => continue,
            };
            let range = keyword.text_range();
            let edit = Edit { span: Span::new(range.start, range.end), replacement: "const".to_owned() };
            let first = names[0].text_range();
            cx.report_span(Span::new(first.start, first.end), crate::symbol(decl), message)
                .fix(applicability, "declare with `const`", vec![edit])
                .emit();
        }
    }
}

/// The names a `let` declaration declares, if all of them start with a value and are
/// never assigned again.
fn constant_names<'a>(scopes: &Scopes<'a>, decl: SyntaxNode<'a>) -> Option<Vec<SyntaxToken<'a>>> {
    let iterated = decl.parent().is_some_and(|p| p.kind() == FOR_IN_STMT || p.kind() == FOR_OF_STMT);
    let mut names = Vec::new();
    for declarator in decl.children().filter(|d| d.kind() == DECLARATOR) {
        if !iterated && declarator.child_token(EQ).is_none() {
            return None;
        }
        for name in declarator.descendants().filter(|n| n.kind() == NAME && binds(*n, declarator)) {
            let token = name.first_token()?;
            let Target::Variable(var) = scopes.resolve_token(token) else { return None };
            if scopes.bindings(var).count() != 1 || scopes.references(var).any(|r| r.access.writes()) {
                return None;
            }
            names.push(token);
        }
    }
    (!names.is_empty()).then_some(names)
}

/// Whether a `NAME` inside a declarator is one it declares, rather than one inside a
/// default value or initializer, such as a parameter of an arrow function.
fn binds(name: SyntaxNode<'_>, declarator: SyntaxNode<'_>) -> bool {
    let mut child = name;
    for ancestor in name.ancestors() {
        if ancestor == declarator {
            return declarator.first_child() == Some(child);
        }
        let pattern = [OBJECT_PATTERN, ARRAY_PATTERN].contains(&ancestor.kind());
        let element = ancestor.kind() == BINDING_ELEMENT && !after_default(ancestor, child);
        if !pattern && !element {
            return false;
        }
        child = ancestor;
    }
    false
}

/// Whether `child` comes after the `=` of a binding element, in its default value.
fn after_default(element: SyntaxNode<'_>, child: SyntaxNode<'_>) -> bool {
    element.child_token(EQ).is_some_and(|eq| eq.text_range().start < child.text_range().start)
}
