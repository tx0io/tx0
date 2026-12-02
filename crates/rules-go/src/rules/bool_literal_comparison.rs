use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::{
    AMP_AMP, BANG, BANG_EQ, BINARY_EXPR, EQ_EQ, EXPR_LIST, GT, GT_EQ, INDEX_EXPR, LT, LT_EQ, NAME, PIPE_PIPE,
    SHORT_VAR_DECL, TYPE_ASSERT_EXPR, UNARY_EXPR,
};
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Decl, DeclKind, Scopes, Target};
use crate::syntax::{operator, unparen};

/// `ok == true`, `done != false`: comparing with a boolean literal says the same as the
/// value itself or its negation, in more words.
///
/// An interface holding a `bool`, such as a value of a `map[string]interface{}`, must be
/// compared with `true`, and `if v {` does not compile there. So values that may be an
/// interface are left alone: an index, a value taken from an index, and a variable or
/// parameter declared as `any`, `interface{...}` or a type parameter. The fix is safe where
/// the operand is known to be a `bool` (a comparison or a logical expression, a variable or
/// parameter declared with the type `bool` or with a value of that form, or the second name
/// of `v, ok := ...`) and unsafe for the rest, such as a call result or a field, whose type
/// is not known here.
pub(crate) struct BoolLiteralComparison(RuleInfo);

impl BoolLiteralComparison {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "bool-literal-comparison",
            Tier::All,
            Level::Warning,
            &["style"],
            "a value is compared with `true` or `false`",
        );
        info.version = 3;
        Self(info)
    }
}

impl Default for BoolLiteralComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BoolLiteralComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(expr) else { continue };
            if op != EQ_EQ && op != BANG_EQ {
                continue;
            }
            let operands: Vec<SyntaxNode<'_>> = expr.children().collect();
            let [left, right] = operands.as_slice() else { continue };
            let (value, literal) = match (literal(*left), literal(*right)) {
                (None, Some(literal)) => (*left, literal),
                (Some(literal), None) => (*right, literal),
                _ => continue,
            };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let safe = known_bool(scopes, value);
            if !safe && may_be_interface(scopes, value) {
                continue;
            }
            let name = if literal { "true" } else { "false" };
            let (message, replacement) = if literal == (op == EQ_EQ) {
                (format!("the comparison with `{name}` can be left out"), cx.text_of(value).to_owned())
            } else {
                (format!("the comparison with `{name}` can be written as a negation"), negation(cx, value))
            };
            let description = format!("write `{replacement}`");
            cx.report(expr, message)
                .fix(
                    if safe { Applicability::Safe } else { Applicability::Unsafe },
                    description,
                    vec![replace(expr, replacement)],
                )
                .emit();
        }
    }
}

/// The text of `!value`: `!ok`, `!(a < b)`, and `ok` for `!ok`.
fn negation(cx: &Context<'_>, value: SyntaxNode<'_>) -> String {
    let text = cx.text_of(value);
    match value.kind() {
        k if k == UNARY_EXPR && operator(value) == Some(BANG) => {
            value.first_child().map_or_else(|| format!("!{text}"), |inner| cx.text_of(inner).to_owned())
        }
        k if k == BINARY_EXPR => format!("!({text})"),
        _ => format!("!{text}"),
    }
}

/// The value of `true` or `false`.
fn literal(node: SyntaxNode<'_>) -> Option<bool> {
    match node.text() {
        b"true" if node.kind() == NAME => Some(true),
        b"false" if node.kind() == NAME => Some(false),
        _ => None,
    }
}

/// Whether an expression is a `bool` by its form: a comparison, `&&`, `||` or `!`.
fn is_bool(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    let op = operator(expr);
    match expr.kind() {
        k if k == BINARY_EXPR => {
            op.is_some_and(|op| [EQ_EQ, BANG_EQ, LT, LT_EQ, GT, GT_EQ, AMP_AMP, PIPE_PIPE].contains(&op))
        }
        k if k == UNARY_EXPR => op == Some(BANG),
        _ => false,
    }
}

/// Whether an expression is known to be a `bool`: by its form, or as a variable or parameter
/// declared with that type, with a value of that form, or as the `ok` of a comma-ok form.
fn known_bool(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if is_bool(expr) {
        return true;
    }
    if expr.kind() != NAME {
        return false;
    }
    let Target::Decl(Decl { kind: DeclKind::Var | DeclKind::Param, ty, value, node, name, .. }) =
        scopes.resolve(expr)
    else {
        return false;
    };
    if let Some(ty) = ty {
        return ty.text() == b"bool";
    }
    if let Some(value) = value {
        return is_bool(value);
    }
    // `v, ok := m[k]`, `v, ok := x.(T)`, `v, ok := <-ch`: the second name is a bool.
    if node.kind() != SHORT_VAR_DECL {
        return false;
    }
    let lists: Vec<SyntaxNode<'_>> = node.children().filter(|c| c.kind() == EXPR_LIST).collect();
    let [names, values] = lists.as_slice() else { return false };
    let names: Vec<SyntaxNode<'_>> = names.children().collect();
    let mut values = values.children();
    let (Some(source), None) = (values.next().map(unparen), values.next()) else { return false };
    let comma_ok = matches!(source.kind(), k if k == INDEX_EXPR || k == TYPE_ASSERT_EXPR)
        || (source.kind() == UNARY_EXPR && operator(source) == Some(tx0_go::kind::ARROW));
    names.len() == 2 && comma_ok && names[1].text_range().start == name.text_range().start
}

/// Whether a value may be an interface holding a `bool`: an index (of a map of `any`, say),
/// a name bound to an index, or a name declared as `any`, `interface{...}` or a type
/// parameter (a short capitalised name such as `T`).
fn may_be_interface(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == INDEX_EXPR {
        return true;
    }
    if expr.kind() != NAME {
        return false;
    }
    let Target::Decl(Decl { kind: DeclKind::Var | DeclKind::Param, ty, value, node, .. }) =
        scopes.resolve(expr)
    else {
        return false;
    };
    if let Some(ty) = ty {
        let ty = ty.text();
        let type_parameter = ty.len() <= 2 && ty.first().is_some_and(u8::is_ascii_uppercase);
        return ty == b"any" || ty.starts_with(b"interface") || type_parameter;
    }
    if value.is_some_and(|v| unparen(v).kind() == INDEX_EXPR) {
        return true;
    }
    // `x, ok := m[k]`: the first name holds an element of the map
    node.kind() == SHORT_VAR_DECL
        && node
            .children()
            .filter(|c| c.kind() == EXPR_LIST)
            .nth(1)
            .is_some_and(|values| values.children().any(|v| unparen(v).kind() == INDEX_EXPR))
}
