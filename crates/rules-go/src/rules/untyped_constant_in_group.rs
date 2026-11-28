use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CONST_DECL, CONST_SPEC, EQ, EXPR_LIST, IDENT};
use tx0_rule::{Context, Rule};

use super::info;

/// ```go
/// const (
///     Red Color = 1
///     Green     = 2
/// )
/// ```
/// Only a constant without a value repeats the type and value of the one before it. A
/// constant with its own value and no type is untyped, so `Green` is an untyped `2`, not a
/// `Color`, and a `switch` over colors or a method of `Color` does not apply to it.
///
/// Reported is a constant in a parenthesized group whose first constant has a type that is
/// not predeclared and a literal value, when the constant has a literal value of the same
/// kind of its own but no type.
pub(crate) struct UntypedConstantInGroup(RuleInfo);

impl UntypedConstantInGroup {
    pub(crate) fn new() -> Self {
        Self(info(
            "untyped-constant-in-group",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a constant in a group of typed constants has a value but no type, so it is untyped",
        ))
    }
}

impl Default for UntypedConstantInGroup {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a constant spec writes a type, and whether it writes a value.
fn parts(spec: tx0_syntax::SyntaxNode<'_>) -> (bool, bool) {
    let typed = spec.children().any(|c| c.kind() != EXPR_LIST);
    (typed, spec.child_token(EQ).is_some())
}

/// The kind of token of a constant's value when it is a single literal.
fn literal_kind(spec: tx0_syntax::SyntaxNode<'_>) -> Option<tx0_syntax::SyntaxKind> {
    let values = spec.children().find(|c| c.kind() == EXPR_LIST)?;
    let mut children = values.children();
    let only = children.next()?;
    if children.next().is_some() || only.kind() != tx0_go::kind::LITERAL {
        return None;
    }
    only.first_token().map(tx0_syntax::SyntaxToken::kind)
}

impl Rule for UntypedConstantInGroup {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = crate::scope::Scopes::of(cx);
        for decl in cx.nodes_of(CONST_DECL) {
            let specs: Vec<_> = decl.children().filter(|c| c.kind() == CONST_SPEC).collect();
            let Some((first, rest)) = specs.split_first() else { continue };
            if parts(*first) != (true, true) {
                continue;
            }
            // Untyped constants of the predeclared types convert to them where used.
            let named = first.children().find(|c| c.kind() != EXPR_LIST).is_some_and(|ty| {
                ty.kind() == tx0_go::kind::TYPE_NAME
                    && !matches!(scopes.resolve_type_name(ty), crate::scope::Target::Builtin(_))
            });
            let Some(kind) = literal_kind(*first).filter(|_| named) else { continue };
            for spec in rest {
                if parts(*spec) == (false, true) && literal_kind(*spec) == Some(kind) {
                    let name =
                        spec.child_token(IDENT).map(|t| String::from_utf8_lossy(t.text()).into_owned());
                    cx.report(
                        *spec,
                        format!(
                            "`{}` is untyped, unlike the first constant of the group",
                            name.unwrap_or_default()
                        ),
                    )
                    .note("give it the type of the group, or leave out its value to repeat the one above")
                    .emit();
                }
            }
        }
    }
}
