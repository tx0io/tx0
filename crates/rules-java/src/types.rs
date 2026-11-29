//! The static types of expressions, as far as one file shows them.
//!
//! [`type_of`] gives the type of an expression when it follows from literals, from the
//! declared types of the variables that [`Scope`](crate::scope) resolves, from casts and
//! instance creations, and from the rules for operators. Class types are told apart only
//! for the few classes the rules ask about, by [`Scopes::type_is`]; any other class,
//! interface or type variable is [`Type::Reference`]. Where the type depends on what the
//! file does not show, such as the result of most method calls, the answer is `None`.

use tx0_java::kind::{
    ARRAY_INIT, ARRAY_TYPE, ASSIGN_EXPR, BANG, BINARY_EXPR, BOOLEAN_KW, BYTE_KW, CAST_EXPR, CHAR_KW,
    CHAR_LITERAL, CLASS_LITERAL, CLASS_TYPE, CONDITIONAL_EXPR, DECLARATOR, DOUBLE_KW, EQ, FALSE_KW,
    FIELD_ACCESS, FLOAT_KW, FLOAT_LITERAL, INSTANCEOF_EXPR, INT_KW, INT_LITERAL, LITERAL, LONG_KW,
    METHOD_CALL, MINUS, NAME_REF, NAME_TOKENS, NEW_ARRAY_EXPR, NEW_EXPR, NULL_KW, PAREN_EXPR, PLUS,
    POSTFIX_EXPR, PREFIX_EXPR, PRIMITIVE_TYPE, RESOURCE, SHORT_KW, STRING_LITERAL, TEXT_BLOCK, THIS_EXPR,
    TILDE, TRUE_KW, VAR_TYPE,
};
use tx0_syntax::SyntaxNode;

use crate::scope::{Scopes, VarKind, Variable};
use crate::syntax::{Call, operation};

/// A static type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Boolean,
    Byte,
    Short,
    Char,
    Int,
    Long,
    Float,
    Double,
    /// One of the classes in [`KNOWN`], by its qualified name.
    Class(&'static str),
    /// Any other class, interface or type variable.
    Reference,
    Array,
    /// The type of `null`.
    Null,
}

/// The classes whose types are told apart.
pub const KNOWN: [&str; 17] = [
    "java.lang.Boolean",
    "java.lang.Byte",
    "java.lang.Character",
    "java.lang.Double",
    "java.lang.Float",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Math",
    "java.lang.Object",
    "java.lang.Short",
    "java.lang.String",
    "java.lang.StringBuilder",
    "java.lang.Thread",
    "java.math.BigDecimal",
    "java.math.BigInteger",
    "java.util.Objects",
    "java.util.Random",
];

pub const STRING: Type = Type::Class("java.lang.String");

impl Type {
    /// Whether the type is a primitive numeric type.
    #[must_use]
    pub fn is_numeric(self) -> bool {
        matches!(
            self,
            Self::Byte | Self::Short | Self::Char | Self::Int | Self::Long | Self::Float | Self::Double
        )
    }

    /// Whether the type is `int` or one that promotes to it.
    #[must_use]
    pub fn is_int_like(self) -> bool {
        matches!(self, Self::Byte | Self::Short | Self::Char | Self::Int)
    }

    #[must_use]
    pub fn is_floating(self) -> bool {
        matches!(self, Self::Float | Self::Double)
    }

    /// Whether the type is a class that wraps a primitive.
    #[must_use]
    pub fn is_boxed(self) -> bool {
        matches!(
            self,
            Self::Class(
                "java.lang.Boolean"
                    | "java.lang.Byte"
                    | "java.lang.Character"
                    | "java.lang.Double"
                    | "java.lang.Float"
                    | "java.lang.Integer"
                    | "java.lang.Long"
                    | "java.lang.Short"
            )
        )
    }

    /// Whether values of the type are references: classes, arrays and `null`.
    #[must_use]
    pub fn is_reference(self) -> bool {
        matches!(self, Self::Class(_) | Self::Reference | Self::Array | Self::Null)
    }

    /// The type after unary numeric promotion.
    fn promoted(self) -> Self {
        if self.is_int_like() { Self::Int } else { self }
    }
}

/// How deep expressions are followed, so that a long chain such as `a + b + c + ...` costs
/// bounded work and stack.
const DEPTH: u32 = 64;

/// The static type of an expression, if this file shows it.
#[must_use]
pub fn type_of(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> Option<Type> {
    type_at(scopes, expr, 0)
}

fn type_at(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, depth: u32) -> Option<Type> {
    if depth > DEPTH {
        return None;
    }
    let next = depth + 1;
    let kind = expr.kind();
    match kind {
        k if k == LITERAL => literal_type(expr),
        k if k == PAREN_EXPR => type_at(scopes, expr.first_child()?, next),
        k if k == NAME_REF || k == FIELD_ACCESS => {
            if let Some(var) = scopes.variable_of(expr) {
                return variable_type_at(scopes, var, next);
            }
            // `array.length`
            let receiver = expr.first_child().filter(|_| k == FIELD_ACCESS)?;
            let name = expr.last_token()?;
            (name.text() == b"length" && type_at(scopes, receiver, next) == Some(Type::Array))
                .then_some(Type::Int)
        }
        k if k == CAST_EXPR => declared_type(scopes, expr.first_child()?),
        k if k == NEW_EXPR => {
            let ty = expr.child(CLASS_TYPE)?;
            declared_type(scopes, ty)
        }
        k if k == NEW_ARRAY_EXPR || k == ARRAY_INIT => Some(Type::Array),
        k if k == INSTANCEOF_EXPR => Some(Type::Boolean),
        k if k == CLASS_LITERAL || k == THIS_EXPR => Some(Type::Reference),
        k if k == ASSIGN_EXPR => type_at(scopes, expr.first_child()?, next),
        k if k == POSTFIX_EXPR => type_at(scopes, expr.first_child()?, next),
        k if k == PREFIX_EXPR => {
            let operand = type_at(scopes, expr.first_child()?, next);
            let token = expr.first_token()?.kind();
            if token == BANG {
                Some(Type::Boolean)
            } else if token == MINUS || token == PLUS || token == TILDE {
                operand.map(unbox).filter(|t| t.is_numeric()).map(Type::promoted)
            } else {
                operand
            }
        }
        k if k == CONDITIONAL_EXPR => {
            let then = type_at(scopes, expr.children().nth(1)?, next)?;
            let otherwise = type_at(scopes, expr.children().nth(2)?, next)?;
            (then == otherwise).then_some(then)
        }
        k if k == BINARY_EXPR => binary_type(scopes, expr, next),
        k if k == METHOD_CALL => call_type(scopes, expr, next),
        _ => None,
    }
}

fn literal_type(expr: SyntaxNode<'_>) -> Option<Type> {
    let token = expr.first_token()?;
    let text = token.text();
    Some(match token.kind() {
        k if k == INT_LITERAL => {
            if text.ends_with(b"l") || text.ends_with(b"L") {
                Type::Long
            } else {
                Type::Int
            }
        }
        k if k == FLOAT_LITERAL => {
            // A hexadecimal literal ends in the digits of its binary exponent or a suffix.
            if text.ends_with(b"f") || text.ends_with(b"F") { Type::Float } else { Type::Double }
        }
        k if k == CHAR_LITERAL => Type::Char,
        k if k == STRING_LITERAL || k == TEXT_BLOCK => STRING,
        k if k == TRUE_KW || k == FALSE_KW => Type::Boolean,
        k if k == NULL_KW => Type::Null,
        _ => return None,
    })
}

fn binary_type(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, depth: u32) -> Option<Type> {
    let op = operation(expr)?;
    match op.operator {
        "==" | "!=" | "<" | "<=" | ">" | ">=" | "&&" | "||" => return Some(Type::Boolean),
        _ => {}
    }
    let left = type_at(scopes, op.left, depth);
    if op.operator == "+" {
        let right = type_at(scopes, op.right, depth);
        if left == Some(STRING) || right == Some(STRING) {
            return Some(STRING);
        }
        return numeric_promotion(left?, right?);
    }
    if matches!(op.operator, "<<" | ">>" | ">>>") {
        return left.map(unbox).filter(|t| t.is_numeric() && !t.is_floating()).map(Type::promoted);
    }
    let right = type_at(scopes, op.right, depth);
    if matches!(op.operator, "&" | "|" | "^") && left.map(unbox) == Some(Type::Boolean) {
        return Some(Type::Boolean);
    }
    numeric_promotion(left?, right?)
}

/// The type of an arithmetic operation on operands of these types.
fn numeric_promotion(left: Type, right: Type) -> Option<Type> {
    let (left, right) = (unbox(left), unbox(right));
    if !left.is_numeric() || !right.is_numeric() {
        return None;
    }
    Some(if left == Type::Double || right == Type::Double {
        Type::Double
    } else if left == Type::Float || right == Type::Float {
        Type::Float
    } else if left == Type::Long || right == Type::Long {
        Type::Long
    } else {
        Type::Int
    })
}

/// The primitive type of a box, or the type itself.
#[must_use]
pub fn unbox(ty: Type) -> Type {
    match ty {
        Type::Class("java.lang.Boolean") => Type::Boolean,
        Type::Class("java.lang.Byte") => Type::Byte,
        Type::Class("java.lang.Character") => Type::Char,
        Type::Class("java.lang.Double") => Type::Double,
        Type::Class("java.lang.Float") => Type::Float,
        Type::Class("java.lang.Integer") => Type::Int,
        Type::Class("java.lang.Long") => Type::Long,
        Type::Class("java.lang.Short") => Type::Short,
        other => other,
    }
}

/// The few calls whose result type does not depend on other files: `toString()` and
/// `hashCode()` of anything, methods of `String` that return strings, numbers or truth
/// values, and `String.valueOf`, `String.format` and `String.join`.
fn call_type(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, depth: u32) -> Option<Type> {
    let call = Call::of(expr)?;
    let name = std::str::from_utf8(call.name.text()).ok()?;
    let count = call.arg_count();
    let receiver = call.receiver?;
    match (name, count) {
        ("toString", 0) => return Some(STRING),
        ("hashCode", 0) => return Some(Type::Int),
        _ => {}
    }
    if names_class(scopes, receiver, "java.lang.String") {
        return matches!(name, "valueOf" | "format" | "join" | "copyValueOf").then_some(STRING);
    }
    if type_at(scopes, receiver, depth) != Some(STRING) {
        return None;
    }
    match name {
        "trim" | "strip" | "stripLeading" | "stripTrailing" | "toLowerCase" | "toUpperCase" | "substring"
        | "replace" | "replaceAll" | "replaceFirst" | "concat" | "repeat" | "intern" | "formatted"
        | "indent" | "stripIndent" | "translateEscapes" => Some(STRING),
        "length" | "indexOf" | "lastIndexOf" | "compareTo" | "compareToIgnoreCase" | "codePointAt" => {
            Some(Type::Int)
        }
        "charAt" => Some(Type::Char),
        "isEmpty" | "isBlank" | "equals" | "equalsIgnoreCase" | "contains" | "startsWith" | "endsWith"
        | "matches" => Some(Type::Boolean),
        _ => None,
    }
}

/// Whether an expression is a simple name or a qualified name for the class `qualified`,
/// as `String` or `java.lang.String`, and not a variable.
#[must_use]
pub fn names_class(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, qualified: &str) -> bool {
    let expr = crate::syntax::unparen(expr);
    if expr.kind() == NAME_REF {
        let Some(token) = expr.first_token() else { return false };
        return scopes.resolve(expr) == crate::scope::Target::Unknown
            && !shadowed_by_field(scopes, expr, token.text())
            && scopes.type_is(token.text(), qualified);
    }
    if expr.kind() == FIELD_ACCESS {
        let mut parts = Vec::new();
        let mut node = expr;
        loop {
            match node.kind() {
                k if k == FIELD_ACCESS => {
                    let Some(name) = node.last_token() else { return false };
                    parts.push(name.text());
                    let Some(inner) = node.first_child() else { return false };
                    node = inner;
                }
                k if k == NAME_REF => {
                    let Some(name) = node.first_token() else { return false };
                    if scopes.resolve(node) != crate::scope::Target::Unknown {
                        return false;
                    }
                    parts.push(name.text());
                    break;
                }
                _ => return false,
            }
        }
        parts.reverse();
        let joined = parts.join(&b'.');
        return joined == qualified.as_bytes();
    }
    false
}

/// Whether a field of the same name is declared in a class around the name: such a name
/// could be the field where its class is not certain, so it is not taken for a type.
fn shadowed_by_field(scopes: &Scopes<'_>, at: SyntaxNode<'_>, name: &[u8]) -> bool {
    let mut node = at;
    while let Some(owner) = crate::scope::this_class(node) {
        if scopes.member(owner, name).is_some() {
            return true;
        }
        node = owner;
    }
    false
}

/// The type of a variable, from its declaration: the declared type, or for `var` the type
/// of its initializer.
#[must_use]
pub fn variable_type(scopes: &Scopes<'_>, var: Variable<'_>) -> Option<Type> {
    variable_type_at(scopes, var, 0)
}

fn variable_type_at(scopes: &Scopes<'_>, var: Variable<'_>, depth: u32) -> Option<Type> {
    if var.array {
        return Some(Type::Array);
    }
    if var.kind == VarKind::EnumConstant {
        return Some(Type::Reference);
    }
    let ty = var.ty?;
    if ty.kind() == VAR_TYPE {
        if depth > DEPTH {
            return None;
        }
        let holder =
            if var.node.kind() == DECLARATOR || var.node.kind() == RESOURCE { Some(var.node) } else { None };
        let init = holder.and_then(|h| {
            let mut after_eq = false;
            h.elements().find_map(|e| match e {
                tx0_syntax::Element::Token(t) if t.kind() == EQ => {
                    after_eq = true;
                    None
                }
                tx0_syntax::Element::Node(n) if after_eq => Some(n),
                _ => None,
            })
        })?;
        // A local declared with `var` in a `for` head takes its type from the loop.
        let in_foreach = var
            .node
            .parent()
            .and_then(SyntaxNode::parent)
            .is_some_and(|p| p.kind() == tx0_java::kind::FOREACH_STMT);
        if in_foreach {
            return None;
        }
        return type_at(scopes, init, depth + 1).filter(|t| *t != Type::Null);
    }
    declared_type(scopes, ty)
}

/// The type a type node denotes.
#[must_use]
pub fn declared_type(scopes: &Scopes<'_>, ty: SyntaxNode<'_>) -> Option<Type> {
    let kind = ty.kind();
    if kind == PRIMITIVE_TYPE {
        let keyword = ty.last_token()?.kind();
        return Some(match keyword {
            k if k == BOOLEAN_KW => Type::Boolean,
            k if k == BYTE_KW => Type::Byte,
            k if k == SHORT_KW => Type::Short,
            k if k == CHAR_KW => Type::Char,
            k if k == INT_KW => Type::Int,
            k if k == LONG_KW => Type::Long,
            k if k == FLOAT_KW => Type::Float,
            k if k == DOUBLE_KW => Type::Double,
            _ => return None,
        });
    }
    if kind == ARRAY_TYPE {
        return Some(Type::Array);
    }
    if kind != CLASS_TYPE {
        return None;
    }
    // A known class is named by its simple name last; most types are not, and are told
    // apart without collecting their names.
    let last = ty
        .elements()
        .filter_map(tx0_syntax::Element::into_token)
        .filter(|t| NAME_TOKENS.contains(t.kind()))
        .last()
        .map(tx0_syntax::SyntaxToken::text);
    let simple_of_known = |name: &[u8]| {
        KNOWN.iter().any(|q| {
            let q = q.as_bytes();
            q.len() > name.len() && q.ends_with(name) && q[q.len() - name.len() - 1] == b'.'
        })
    };
    if !last.is_some_and(simple_of_known) {
        return Some(Type::Reference);
    }
    // The names of the type, without annotations and type arguments.
    let mut parts: Vec<&[u8]> = Vec::new();
    for element in ty.elements() {
        if let tx0_syntax::Element::Token(t) = element
            && NAME_TOKENS.contains(t.kind())
        {
            parts.push(t.text());
        }
    }
    let known = |qualified: &str| -> bool {
        match parts.as_slice() {
            [simple] => scopes.type_is(simple, qualified),
            _ => parts.join(&b'.') == qualified.as_bytes(),
        }
    };
    Some(KNOWN.iter().find(|q| known(q)).map_or(Type::Reference, |q| Type::Class(q)))
}

/// The class type an expression is declared with: the declared type of the variable it
/// names, the type of the `var` initializer that creates it, or the class an instance
/// creation names. `None` for arrays, primitives and anything else.
#[must_use]
pub fn class_type_of<'a>(scopes: &Scopes<'a>, expr: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    let expr = crate::syntax::unparen(expr);
    if expr.kind() == NEW_EXPR {
        return expr.child(CLASS_TYPE).filter(|_| expr.child(tx0_java::kind::CLASS_BODY).is_none());
    }
    let var = scopes.variable_of(expr)?;
    if var.array {
        return None;
    }
    let ty = var.ty?;
    if ty.kind() == CLASS_TYPE {
        return Some(ty);
    }
    if ty.kind() != VAR_TYPE {
        return None;
    }
    let init = var.node.children().filter(|c| c.kind() == NEW_EXPR).last()?;
    init.child(CLASS_TYPE).filter(|_| init.child(tx0_java::kind::CLASS_BODY).is_none())
}

/// Whether an expression is declared with the class `qualified`, as [`class_type_of`]
/// finds it.
#[must_use]
pub fn is_class(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, qualified: &str) -> bool {
    class_type_of(scopes, expr).is_some_and(|ty| crate::decl::names_type(scopes, ty, qualified))
}

/// The class a primitive type boxes to, such as `java.lang.Integer` for `int`, or the type
/// itself.
pub(crate) fn boxed(ty: Type) -> Type {
    match ty {
        Type::Boolean => Type::Class("java.lang.Boolean"),
        Type::Byte => Type::Class("java.lang.Byte"),
        Type::Short => Type::Class("java.lang.Short"),
        Type::Char => Type::Class("java.lang.Character"),
        Type::Int => Type::Class("java.lang.Integer"),
        Type::Long => Type::Class("java.lang.Long"),
        Type::Float => Type::Class("java.lang.Float"),
        Type::Double => Type::Class("java.lang.Double"),
        other => other,
    }
}
