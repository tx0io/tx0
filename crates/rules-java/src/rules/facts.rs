//! Small facts about expressions and declarations that the rules on bugs, frameworks,
//! regular expressions and idioms share: constant values, the classes of receivers,
//! constants of enums and the arguments of annotations.

use tx0_java::kind::{
    ANNOTATION, ANNOTATION_ARGS, ARRAY_ACCESS, ARRAY_TYPE, ASSIGN_EXPR, CHAR_LITERAL, ELEMENT_VALUE_ARRAY,
    ELEMENT_VALUE_PAIR, FIELD_ACCESS, INT_LITERAL, LITERAL, MINUS, MINUS2, MODIFIERS, NAME_REF, NAME_TOKENS,
    PLUS2, POSTFIX_EXPR, PREFIX_EXPR, PRIMITIVE_TYPE, QUALIFIED_NAME,
};
use tx0_syntax::{SyntaxNode, SyntaxToken};

use crate::scope::{Scopes, Target, Variable};
use crate::syntax::{Call, int_literal, unparen};
use crate::types::{Type, declared_type, is_class, names_class};

/// The value of an integer constant written as a literal, possibly negated and in
/// parentheses, as `-1` or `(0x10)`.
pub(crate) fn int_value(expr: SyntaxNode<'_>) -> Option<i64> {
    let expr = unparen(expr);
    if expr.kind() == LITERAL {
        let token = expr.first_token()?;
        if token.kind() == INT_LITERAL {
            return int_literal(token.text()).map(|(v, _)| v);
        }
        if token.kind() == CHAR_LITERAL {
            let text = std::str::from_utf8(token.text()).ok()?;
            let inner = text.strip_prefix('\'')?.strip_suffix('\'')?;
            let mut chars = inner.chars();
            let c = chars.next()?;
            return (c != '\\' && chars.next().is_none()).then_some(i64::from(u32::from(c)));
        }
        return None;
    }
    if expr.kind() == PREFIX_EXPR && expr.first_token().is_some_and(|t| t.kind() == MINUS) {
        return int_value(expr.first_child()?).map(|v| -v);
    }
    None
}

/// Whether an expression is a call of one of `methods` on the class `class`, as
/// `Instant.now()` for `("java.time.Instant", &["now"])`.
pub(crate) fn static_call(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, class: &str, methods: &[&str]) -> bool {
    let Some(call) = Call::of(unparen(expr)) else { return false };
    methods.iter().any(|m| call.named(m)) && call.receiver.is_some_and(|r| names_class(scopes, r, class))
}

/// Whether an expression has the class `class`: a variable declared with it, an instance
/// creation of it, or a call of one of its static `factories`.
pub(crate) fn has_class(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, class: &str, factories: &[&str]) -> bool {
    is_class(scopes, expr, class) || static_call(scopes, expr, class, factories)
}

/// The name of a constant of the class `class` that an expression names: `MONTHS` for
/// `ChronoUnit.MONTHS` or `java.time.temporal.ChronoUnit.MONTHS`.
pub(crate) fn constant_of<'a>(scopes: &Scopes<'_>, expr: SyntaxNode<'a>, class: &str) -> Option<&'a [u8]> {
    let expr = unparen(expr);
    if expr.kind() != FIELD_ACCESS {
        return None;
    }
    let owner = expr.first_child()?;
    let name = expr.last_token().filter(|t| NAME_TOKENS.contains(t.kind()))?;
    names_class(scopes, owner, class).then(|| name.text())
}

/// The local variable or parameter a `NAME_REF` resolves to.
pub(crate) fn local_var<'a>(scopes: &Scopes<'a>, expr: SyntaxNode<'_>) -> Option<Variable<'a>> {
    let expr = unparen(expr);
    if expr.kind() != NAME_REF {
        return None;
    }
    match scopes.resolve(expr) {
        Target::Variable(var) if !var.kind.is_member() => Some(var),
        _ => None,
    }
}

/// The type of the elements of the array an `ARRAY_ACCESS` reads, when the array is a
/// variable declared with a one-dimensional array of a primitive type.
pub(crate) fn element_type(scopes: &Scopes<'_>, access: SyntaxNode<'_>) -> Option<Type> {
    let access = unparen(access);
    if access.kind() != ARRAY_ACCESS {
        return None;
    }
    let var = scopes.variable_of(access.first_child()?)?;
    let ty = var.ty?;
    let element =
        if ty.kind() == ARRAY_TYPE {
            if var.array {
                return None;
            }
            let dims = ty.child(tx0_java::kind::DIMS)?;
            if dims.child_tokens().filter(|t| t.kind() == tx0_java::kind::L_BRACK).count() != 1 {
                return None;
            }
            ty.child(PRIMITIVE_TYPE)?
        } else if ty.kind() == PRIMITIVE_TYPE && var.array {
            if var.node.child(tx0_java::kind::DIMS).is_some_and(|d| {
                d.child_tokens().filter(|t| t.kind() == tx0_java::kind::L_BRACK).count() != 1
            }) {
                return None;
            }
            ty
        } else {
            return None;
        };
    declared_type(scopes, element)
}

/// The annotations of a declaration with one of the given simple names.
pub(crate) fn annotations_named<'a>(decl: SyntaxNode<'a>, names: &[&str]) -> Vec<SyntaxNode<'a>> {
    decl.child(MODIFIERS)
        .into_iter()
        .flat_map(SyntaxNode::children)
        .filter(|a| a.kind() == ANNOTATION)
        .filter(|a| annotation_simple_name(*a).is_some_and(|n| names.iter().any(|w| w.as_bytes() == n)))
        .collect()
}

/// The simple name of an annotation, as `GetMapping` for `@org.x.GetMapping("/")`.
pub(crate) fn annotation_simple_name(annotation: SyntaxNode<'_>) -> Option<&[u8]> {
    annotation
        .child(QUALIFIED_NAME)?
        .tokens()
        .filter(|t| NAME_TOKENS.contains(t.kind()))
        .last()
        .map(|t: SyntaxToken<'_>| t.text())
}

/// Whether an annotation is one of the `qualified` types: written with that qualified name,
/// or with its simple name where the imports of the file make it mean that type.
pub(crate) fn annotation_means(scopes: &Scopes<'_>, annotation: SyntaxNode<'_>, qualified: &[&str]) -> bool {
    let Some(name) = annotation.child(QUALIFIED_NAME) else { return false };
    let text: Vec<u8> = name
        .tokens()
        .filter(|t| NAME_TOKENS.contains(t.kind()) || t.text() == b".")
        .flat_map(|t| t.text().iter().copied())
        .collect();
    if text.contains(&b'.') {
        return qualified.iter().any(|q| q.as_bytes() == text.as_slice());
    }
    qualified.iter().any(|q| scopes.type_is(&text, q))
}

/// The value given for an element of an annotation: for `value`, also the single value
/// written without a name.
pub(crate) fn annotation_value<'a>(annotation: SyntaxNode<'a>, element: &str) -> Option<SyntaxNode<'a>> {
    let args = annotation.child(ANNOTATION_ARGS)?;
    for child in args.children() {
        if child.kind() == ELEMENT_VALUE_PAIR {
            if child.first_token().is_some_and(|t| t.text() == element.as_bytes()) {
                return child.children().last();
            }
        } else if element == "value" {
            return Some(child);
        }
    }
    None
}

/// The string literals of an annotation value: one, or those of an array `{"a", "b"}`.
/// `None` when any part is not a plain string literal.
pub(crate) fn annotation_strings(value: SyntaxNode<'_>) -> Option<Vec<String>> {
    if value.kind() == ELEMENT_VALUE_ARRAY {
        return value.children().map(|v| super::support::string_value(v)).collect();
    }
    super::support::string_value(value).map(|s| vec![s])
}

/// Whether an expression changes a variable: an assignment to it, or `++` or `--` on it.
pub(crate) fn changed_by(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let kind = node.kind();
    if kind == ASSIGN_EXPR {
        return node.first_child();
    }
    if (kind == PREFIX_EXPR || kind == POSTFIX_EXPR)
        && node.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2)
    {
        return node.first_child();
    }
    None
}

/// Whether anything inside `within` changes the variable `var`.
pub(crate) fn changes(scopes: &Scopes<'_>, within: SyntaxNode<'_>, var: Variable<'_>) -> bool {
    within.descendants().filter_map(changed_by).any(|target| scopes.variable_of(target) == Some(var))
}

/// Reports a finding at a single token, such as a keyword, so that the finding's text does
/// not take in the comments of a whole statement.
pub(crate) fn report_token(
    cx: &mut tx0_rule::Context<'_>,
    token: SyntaxToken<'_>,
    message: impl Into<String>,
) {
    let range = token.text_range();
    let symbol = crate::symbol(token.parent());
    cx.report_span(tx0_diagnostics::Span::new(range.start, range.end), symbol, message).emit();
}

/// An edit that removes a statement together with the indentation before it and the line
/// break after it, when it stands on a line of its own.
pub(crate) fn remove_statement(text: &str, node: SyntaxNode<'_>) -> tx0_diagnostics::Edit {
    let mut edit = super::support::remove_line(text, node);
    let before = &text[..edit.span.start as usize];
    let indent = before.len() - before.trim_end_matches([' ', '\t']).len();
    if before[..before.len() - indent].ends_with('\n') && edit.span.end > node.text_range().end {
        edit.span =
            tx0_diagnostics::Span::new(edit.span.start - u32::try_from(indent).unwrap_or(0), edit.span.end);
    }
    edit
}
