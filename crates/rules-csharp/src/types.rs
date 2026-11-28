//! The declared types of the variables a file uses, as far as the file shows them.
//!
//! A simple name is looked up in the scopes around it: the locals declared before it in
//! the enclosing blocks, the variables of `for`, `foreach`, `using`, `fixed` and `catch`,
//! the parameters of the enclosing members, local functions and lambdas, and the fields,
//! properties and primary constructor parameters of the enclosing types. The type is the
//! text of the declared type without blanks, such as `int`, `string[]` or
//! `List<string>`; for `var`, the type of an initializer whose type shows: a literal, a
//! `new` expression or a cast. A name bound anywhere in its member by a pattern or an `out`
//! argument has no type here, since such a binding may shadow what the lookup finds: the
//! rules that ask stay silent.

use tx0_csharp::kind::{
    ARRAY_CREATION, ARRAY_TYPE, BLOCK, CAST_EXPR, CATCH_CLAUSE, CATCH_DECL, CHAR_LITERAL, COMPILATION_UNIT,
    DECLARATION_EXPR, DECLARATION_PATTERN, FALSE_KW, FIELD_DECL, FIXED_STMT, FOR_STMT, FOREACH_STMT,
    FUNCTION_POINTER_TYPE, GLOBAL_STMT, IDENT, INT_LITERAL, INTERPOLATED_STRING, LAMBDA_EXPR, LITERAL,
    LOCAL_DECL, NAME, NAME_REF, NAMED_TYPE, NULLABLE_TYPE, OBJECT_CREATION, PARAM, PARAM_LIST,
    PAREN_DESIGNATION, POINTER_TYPE, PREDEFINED_TYPE, PROPERTY_DECL, REAL_LITERAL, REF_TYPE, STRING_LITERAL,
    SWITCH_SECTION, TRUE_KW, TUPLE_TYPE, TYPE_BODY, USING_STMT, VAR_DECLARATOR, VAR_PATTERN,
};
use tx0_syntax::{SyntaxKind, SyntaxNode};

use crate::syntax::{BODIES, TYPE_DECLS, enclosing_body, unparen};

/// Kinds of type nodes.
const TYPES: [SyntaxKind; 8] = [
    PREDEFINED_TYPE,
    NAMED_TYPE,
    NULLABLE_TYPE,
    ARRAY_TYPE,
    POINTER_TYPE,
    TUPLE_TYPE,
    REF_TYPE,
    FUNCTION_POINTER_TYPE,
];

/// The text of a type node without blanks and comments.
pub(crate) fn type_text(ty: SyntaxNode<'_>) -> String {
    ty.tokens().map(|t| String::from_utf8_lossy(t.text()).into_owned()).collect()
}

/// The type child of a declaration.
pub(crate) fn type_child(decl: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    decl.children().find(|c| TYPES.contains(&c.kind()))
}

/// The type of an expression, where it shows: literals, `new`, casts and names with a
/// declared type.
pub(crate) fn type_of(expr: SyntaxNode<'_>) -> Option<String> {
    let expr = unparen(expr);
    let kind = expr.kind();
    if kind == LITERAL {
        let token = expr.first_token()?;
        let tk = token.kind();
        let name = if tk == STRING_LITERAL {
            "string"
        } else if tk == CHAR_LITERAL {
            "char"
        } else if tk == TRUE_KW || tk == FALSE_KW {
            "bool"
        } else if tk == INT_LITERAL {
            int_literal_type(token.text())
        } else if tk == REAL_LITERAL {
            real_literal_type(token.text())
        } else {
            return None;
        };
        return Some(name.to_owned());
    }
    if kind == INTERPOLATED_STRING {
        return Some("string".to_owned());
    }
    if kind == OBJECT_CREATION || kind == ARRAY_CREATION || kind == CAST_EXPR {
        let text = type_text(type_child(expr)?);
        return Some(if kind == ARRAY_CREATION && !text.ends_with(']') { format!("{text}[]") } else { text });
    }
    if kind == NAME_REF {
        return declared_type(expr);
    }
    None
}

fn int_literal_type(text: &[u8]) -> &'static str {
    let lower: Vec<u8> = text.iter().map(u8::to_ascii_lowercase).collect();
    let hex = lower.starts_with(b"0x");
    let suffix: Vec<u8> = lower.iter().rev().take_while(|&&b| b == b'u' || b == b'l').copied().collect();
    let _ = hex;
    match (suffix.contains(&b'u'), suffix.contains(&b'l')) {
        (true, true) => "ulong",
        (false, true) => "long",
        (true, false) => "uint",
        (false, false) => "int",
    }
}

fn real_literal_type(text: &[u8]) -> &'static str {
    match text.last().map(u8::to_ascii_lowercase) {
        Some(b'f') => "float",
        Some(b'm') => "decimal",
        _ => "double",
    }
}

/// The declared type of the variable that the simple name `name_ref` refers to.
pub(crate) fn declared_type(name_ref: SyntaxNode<'_>) -> Option<String> {
    if name_ref.kind() != NAME_REF || name_ref.children().next().is_some() {
        return None;
    }
    let name = name_ref.child_token(IDENT)?.text();
    let decl = declaration(name_ref, name)?;
    decl_type(decl)
}

/// The type of a found declaration: the `NAME` node of a variable, parameter, field or
/// property.
fn decl_type(name: SyntaxNode<'_>) -> Option<String> {
    let parent = name.parent()?;
    let holder = if parent.kind() == VAR_DECLARATOR { parent.parent()? } else { parent };
    let text = type_text(type_child(holder)?);
    if text == "var" {
        let init = parent.children().filter(|c| c.kind() != NAME).last()?;
        return type_of(init);
    }
    Some(text)
}

/// The `NAME` node that declares `name` as seen from `from`.
pub(crate) fn declaration<'a>(from: SyntaxNode<'a>, name: &[u8]) -> Option<SyntaxNode<'a>> {
    if let Some(function) = outermost_function(from) {
        let bound = function.descendants().filter(|n| n.kind() == NAME && n.text() == name).any(|n| {
            n.parent().is_some_and(|p| {
                [DECLARATION_EXPR, DECLARATION_PATTERN, VAR_PATTERN, PAREN_DESIGNATION].contains(&p.kind())
            })
        });
        if bound {
            return None;
        }
    }
    let mut child = from;
    for ancestor in from.ancestors() {
        if let Some(found) = declared_in(ancestor, child, name) {
            return found;
        }
        child = ancestor;
    }
    None
}

/// What the scope of `ancestor` says about `name`, seen from its child `child`: `None` to
/// keep looking outward, `Some(None)` when the name is known but has no usable declaration.
#[allow(clippy::option_option)]
fn declared_in<'a>(
    ancestor: SyntaxNode<'a>,
    child: SyntaxNode<'a>,
    name: &[u8],
) -> Option<Option<SyntaxNode<'a>>> {
    let kind = ancestor.kind();
    if kind == BLOCK || kind == SWITCH_SECTION || kind == COMPILATION_UNIT {
        return ancestor
            .children()
            .take_while(|c| c.id() != child.id())
            .filter_map(|c| if c.kind() == GLOBAL_STMT { c.first_child() } else { Some(c) })
            .filter(|c| c.kind() == LOCAL_DECL)
            .flat_map(declarator_names)
            .filter(|n| n.text() == name)
            .last()
            .map(Some);
    }
    if kind == FOR_STMT || kind == USING_STMT || kind == FIXED_STMT {
        return ancestor
            .child(LOCAL_DECL)
            .into_iter()
            .flat_map(declarator_names)
            .find(|n| n.text() == name)
            .map(Some);
    }
    if kind == FOREACH_STMT || kind == CATCH_CLAUSE {
        let holder = if kind == CATCH_CLAUSE { ancestor.child(CATCH_DECL) } else { Some(ancestor) };
        return holder.and_then(|h| h.child(NAME)).filter(|n| n.text() == name).map(Some);
    }
    if kind == LAMBDA_EXPR
        && ancestor.child(PARAM).and_then(|p| p.child(NAME)).is_some_and(|n| n.text() == name)
    {
        return Some(None);
    }
    if BODIES.contains(&kind) || TYPE_DECLS.contains(&kind) {
        let param = ancestor
            .child(PARAM_LIST)
            .into_iter()
            .flat_map(SyntaxNode::children)
            .filter(|p| p.kind() == PARAM)
            .filter_map(|p| p.child(NAME))
            .find(|n| n.text() == name);
        if let Some(param) = param {
            return Some(type_child(param.parent()?).map(|_| param));
        }
        if TYPE_DECLS.contains(&kind) {
            return ancestor
                .child(TYPE_BODY)
                .into_iter()
                .flat_map(SyntaxNode::children)
                .flat_map(|m| {
                    if m.kind() == FIELD_DECL {
                        declarator_names(m).collect::<Vec<_>>()
                    } else if m.kind() == PROPERTY_DECL {
                        m.child(NAME).into_iter().collect()
                    } else {
                        Vec::new()
                    }
                })
                .find(|n| n.text() == name)
                .map(Some);
        }
    }
    None
}

fn declarator_names(decl: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxNode<'_>> {
    decl.children().filter(|d| d.kind() == VAR_DECLARATOR).filter_map(|d| d.child(NAME))
}

/// The outermost member around a node, lambdas and local functions included in it.
fn outermost_function(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut found = enclosing_body(node)?;
    while let Some(outer) = enclosing_body(found) {
        found = outer;
    }
    Some(found)
}

/// Whether a type text names an integral type.
pub(crate) fn is_integral(ty: &str) -> bool {
    matches!(
        ty,
        "int" | "uint" | "long" | "ulong" | "short" | "ushort" | "byte" | "sbyte" | "char" | "nint" | "nuint"
    )
}

/// Whether a type text names an array.
pub(crate) fn is_array(ty: &str) -> bool {
    ty.ends_with(']')
}
