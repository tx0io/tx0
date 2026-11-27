use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    CONST_KW, DECLARATOR, EQ, LET_KW, NAME, NAME_REF, RETURN_STMT, THROW_STMT, TYPE_ANNOTATION, VAR_DECL,
};

use super::info;
use crate::scope::{Scopes, Target};

/// `const result = compute(); return result;` gives a name to a value only to hand it on
/// in the next statement, which adds a line and a name without saying more than `return
/// compute();`.
///
/// The variable must be declared with `const` or `let` in the statement right before the
/// `return` or `throw`, as the only variable of that declaration, without a type
/// annotation, and must be used nowhere else. The fix writes the value into the `return`
/// or `throw`; it is unsafe, since in TypeScript the return type of the function then
/// types the value, which can change what is inferred for it.
pub(crate) struct ReturnOfFreshVariable(RuleInfo);

impl ReturnOfFreshVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "return-of-fresh-variable",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a value is stored in a variable only to be returned or thrown right after",
        ))
    }
}

impl Default for ReturnOfFreshVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReturnOfFreshVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let exits: Vec<_> = cx.nodes_of(RETURN_STMT).chain(cx.nodes_of(THROW_STMT)).collect();
        for exit in exits {
            let Some(value) = exit.first_child().filter(|v| v.kind() == NAME_REF) else { continue };
            let Some(declaration) = previous_statement(exit).filter(|d| d.kind() == VAR_DECL) else {
                continue;
            };
            if declaration.child_token(CONST_KW).is_none() && declaration.child_token(LET_KW).is_none() {
                continue;
            }
            let mut declarators = declaration.children().filter(|d| d.kind() == DECLARATOR);
            let (Some(declarator), None) = (declarators.next(), declarators.next()) else { continue };
            if declarator.child(TYPE_ANNOTATION).is_some() || declarator.child_token(EQ).is_none() {
                continue;
            }
            let Some(name) = declarator.first_child().filter(|n| n.kind() == NAME) else { continue };
            let Some(init) = declarator.children().last().filter(|i| *i != name) else { continue };
            let Target::Variable(var) = scopes.resolve(value) else { continue };
            if scopes.resolve(name) != Target::Variable(var) || scopes.references(var).count() != 2 {
                continue;
            }
            let (keyword, done) =
                if exit.kind() == RETURN_STMT { ("return", "returned") } else { ("throw", "thrown") };
            let start = declaration.text_range().start;
            let end = value.text_range().end;
            let replacement = format!("{keyword} {}", cx.text_of(init));
            let message = format!(
                "`{}` is {done} right after it is declared; {keyword} the value directly",
                String::from_utf8_lossy(value.text())
            );
            cx.report(value, message)
                .fix(
                    Applicability::Unsafe,
                    format!("{keyword} the value directly"),
                    vec![Edit { span: Span::new(start, end), replacement }],
                )
                .emit();
        }
    }
}

/// The statement right before another in the same list.
fn previous_statement(statement: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let parent = statement.parent()?;
    parent.children().take_while(|c| *c != statement).last()
}
