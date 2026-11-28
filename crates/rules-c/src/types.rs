//! The little of C's types that a declaration in the same file shows.
//!
//! [`type_of`] works out the type of a name, a field, a subscript, a dereference or a
//! literal from the declarations in the file: the keywords among the specifiers, the
//! pointers, arrays and parameter lists of the declarator, the type names declared with
//! `typedef` in the file and the type names of the standard library whose meaning is fixed,
//! such as `size_t` and `uint32_t`. Whatever depends on something the file does not show
//! has no type: a type name declared in a header, a macro among the specifiers, `typeof`,
//! and any declaration that a conditional directive may make differently, see
//! [`Decl::certain`].

use tx0_c::kind::{
    AMP, ARRAY_DECLARATOR, ARROW, ATTRIBUTE_SPEC, BOOL_KW, CHAR_KW, COMPLEX_KW, CONST_KW, DOUBLE_KW,
    ENUM_SPEC, EXTENDED_FLOAT_KW, FIELD_EXPR, FLOAT_KW, FLOAT_LITERAL, FUNCTION_DECLARATOR, IMAGINARY_KW,
    INDEX_EXPR, INT_KW, INT_LITERAL, INT128_KW, LITERAL, LONG_KW, MACRO_SPECIFIER, NAME_REF, PARAM_LIST,
    PAREN_DECLARATOR, POINTER_DECLARATOR, PREFIX_EXPR, QUALIFIERS, SHORT_KW, SIGNED_KW, STAR, STORAGE,
    STRING_LITERAL, STRUCT_SPEC, TOKEN_TREE, TYPE_KEYWORDS, TYPEDEF_NAME, UNION_SPEC, UNSIGNED_KW, VOID_KW,
    VOLATILE_KW,
};
use tx0_syntax::{Element, SyntaxNode};

use crate::scope::{Decl, DeclKind, Scopes, Target};
use crate::syntax::{DECLARATORS, declarator_name_node, int_literal, unparen};

/// A step from a declared name towards the type in its specifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Derived {
    /// A pointer, and whether the pointer itself is `volatile`.
    Pointer {
        volatile: bool,
    },
    Array,
    Function,
}

/// The type the specifiers name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base<'a> {
    /// An unsigned integer type other than `bool`.
    Unsigned,
    /// A signed integer type, `char` with `signed` included.
    Signed,
    /// `char` without `signed` or `unsigned`, whose signedness depends on the compiler.
    Char,
    Bool,
    Floating,
    Enum,
    /// A struct or union, with its definition if the file has it.
    Record(Option<SyntaxNode<'a>>),
    Void,
}

/// A type, as far as [`type_of`] works it out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Type<'a> {
    /// From the outside in: `char *p[4]` is an array of pointers.
    pub derived: Vec<Derived>,
    pub base: Base<'a>,
    /// Whether the specifiers say `volatile`.
    pub base_volatile: bool,
    /// Whether the value is read through a `volatile` object, as a field of a volatile
    /// struct is.
    pub through_volatile: bool,
}

impl<'a> Type<'a> {
    fn scalar(base: Base<'a>) -> Self {
        Self { derived: Vec::new(), base, base_volatile: false, through_volatile: false }
    }

    /// Whether reading the value reads a `volatile` object.
    #[must_use]
    pub fn is_volatile(&self) -> bool {
        self.through_volatile
            || match self.derived.first() {
                Some(Derived::Pointer { volatile }) => *volatile,
                Some(_) => false,
                None => self.base_volatile,
            }
    }

    #[must_use]
    pub fn is_pointer(&self) -> bool {
        matches!(self.derived.first(), Some(Derived::Pointer { .. }))
    }

    #[must_use]
    pub fn is_array(&self) -> bool {
        matches!(self.derived.first(), Some(Derived::Array))
    }

    /// Whether it is an integer type that is certainly unsigned, `bool` included.
    #[must_use]
    pub fn is_unsigned(&self) -> bool {
        self.derived.is_empty() && matches!(self.base, Base::Unsigned | Base::Bool)
    }

    /// Whether it is an integer, an enum or a pointer, as opposed to a floating type, a
    /// struct, or an array.
    #[must_use]
    pub fn is_integer_or_pointer(&self) -> bool {
        match self.derived.first() {
            Some(Derived::Pointer { .. }) => true,
            Some(_) => false,
            None => matches!(self.base, Base::Unsigned | Base::Signed | Base::Char | Base::Bool | Base::Enum),
        }
    }

    /// The type after one pointer or array step is taken away, as by `*p` or `p[i]`.
    #[must_use]
    pub fn pointee(&self) -> Option<Self> {
        match self.derived.first() {
            Some(Derived::Pointer { .. } | Derived::Array) => {
                let mut inner = self.clone();
                inner.derived.remove(0);
                inner.through_volatile = false;
                Some(inner)
            }
            _ => None,
        }
    }
}

/// Whether specifiers name a type, as opposed to declarations without one that are macro
/// uses, such as `static DEFINE_MUTEX(lock);`.
pub(crate) fn names_a_type(specifiers: SyntaxNode<'_>) -> bool {
    specifiers.elements().any(|e| match e {
        Element::Token(t) => TYPE_KEYWORDS.contains(t.kind()),
        Element::Node(n) => ![ATTRIBUTE_SPEC].contains(&n.kind()),
    })
}

/// The steps from the name of a declarator to its specifiers' type.
#[must_use]
pub fn derivations(declarator: SyntaxNode<'_>) -> Option<Vec<Derived>> {
    let name = declarator_name_node(declarator)?;
    let mut out = Vec::new();
    if name == declarator {
        return Some(out);
    }
    for ancestor in name.ancestors() {
        let kind = ancestor.kind();
        if kind == POINTER_DECLARATOR {
            out.push(Derived::Pointer { volatile: ancestor.child_tokens().any(|t| t.kind() == VOLATILE_KW) });
        } else if kind == ARRAY_DECLARATOR {
            out.push(Derived::Array);
        } else if kind == FUNCTION_DECLARATOR {
            out.push(Derived::Function);
        } else if kind != PAREN_DECLARATOR {
            return None;
        }
        if ancestor == declarator {
            return Some(out);
        }
    }
    None
}

/// Whether a declarator declares a function rather than a pointer to one or a variable.
pub(crate) fn declares_function(declarator: SyntaxNode<'_>) -> bool {
    derivations(declarator).is_some_and(|d| d.first() == Some(&Derived::Function))
}

/// The parameter list of the function a definition's declarator declares: the one nearest
/// to the name.
pub(crate) fn definition_params(declarator: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let name = declarator_name_node(declarator)?;
    let function = name
        .ancestors()
        .take_while(|a| DECLARATORS.contains(&a.kind()))
        .find(|a| a.kind() == FUNCTION_DECLARATOR)?;
    function.child(PARAM_LIST)
}

/// The type of a declared variable, parameter, field or type name, if the file shows it.
#[must_use]
pub fn decl_type<'a>(scopes: &Scopes<'a>, decl: &Decl<'a>) -> Option<Type<'a>> {
    decl_type_at(scopes, decl, 0)
}

const MAX_TYPEDEFS: u32 = 8;

fn decl_type_at<'a>(scopes: &Scopes<'a>, decl: &Decl<'a>, depth: u32) -> Option<Type<'a>> {
    if depth > MAX_TYPEDEFS || !decl.certain() {
        return None;
    }
    if decl.kind == DeclKind::Enumerator {
        return Some(Type::scalar(Base::Signed));
    }
    let specifiers = decl.specifiers?;
    let declarator = decl.declarator?;
    let mut derived = derivations(declarator)?;
    let mut ty = specifiers_type(scopes, specifiers, depth)?;
    derived.append(&mut ty.derived);
    ty.derived = derived;
    Some(ty)
}

/// The type that specifiers and a declarator give together, as in a parameter or a
/// function definition, where the file shows it.
pub(crate) fn declared_type<'a>(
    scopes: &Scopes<'a>,
    specifiers: SyntaxNode<'a>,
    declarator: SyntaxNode<'a>,
) -> Option<Type<'a>> {
    let mut derived = derivations(declarator)?;
    let mut ty = specifiers_type(scopes, specifiers, 0)?;
    derived.append(&mut ty.derived);
    ty.derived = derived;
    Some(ty)
}

/// The type that specifiers name.
fn specifiers_type<'a>(scopes: &Scopes<'a>, specifiers: SyntaxNode<'a>, depth: u32) -> Option<Type<'a>> {
    let mut volatile = false;
    let (mut unsigned, mut signed, mut char, mut integer, mut floating, mut boolean, mut void) =
        (false, false, false, false, false, false, false);
    let mut named: Option<Type<'a>> = None;
    for element in specifiers.elements() {
        match element {
            Element::Token(t) => {
                let kind = t.kind();
                if kind == VOLATILE_KW {
                    volatile = true;
                } else if kind == UNSIGNED_KW {
                    unsigned = true;
                } else if kind == SIGNED_KW {
                    signed = true;
                } else if kind == CHAR_KW {
                    char = true;
                } else if [INT_KW, SHORT_KW, LONG_KW, INT128_KW].contains(&kind) {
                    integer = true;
                } else if [FLOAT_KW, DOUBLE_KW, EXTENDED_FLOAT_KW, COMPLEX_KW, IMAGINARY_KW].contains(&kind) {
                    floating = true;
                } else if kind == BOOL_KW {
                    boolean = true;
                } else if kind == VOID_KW {
                    void = true;
                } else if !(QUALIFIERS.contains(kind) || STORAGE.contains(kind) || kind == CONST_KW) {
                    return None;
                }
            }
            Element::Node(n) => {
                let kind = n.kind();
                if kind == ATTRIBUTE_SPEC {
                    continue;
                }
                if kind == MACRO_SPECIFIER {
                    if attribute_like(n) {
                        continue;
                    }
                    return None;
                }
                if named.is_some() {
                    return None;
                }
                named = Some(if kind == TYPEDEF_NAME {
                    match scopes.resolve(n) {
                        Target::Decl(d) if d.kind == DeclKind::Typedef => {
                            decl_type_at(scopes, &d, depth + 1)?
                        }
                        Target::Decl(_) | Target::Macro => return None,
                        Target::Unknown => Type::scalar(standard_type(n.text())?),
                    }
                } else if kind == STRUCT_SPEC || kind == UNION_SPEC {
                    Type::scalar(Base::Record(scopes.tag_of(n).map(|d| d.node)))
                } else if kind == ENUM_SPEC {
                    Type::scalar(Base::Enum)
                } else {
                    return None;
                });
            }
        }
    }
    let mut ty = match named {
        Some(ty) if !(unsigned || signed || char || integer || floating || boolean || void) => ty,
        None if floating => Type::scalar(Base::Floating),
        None if boolean => Type::scalar(Base::Bool),
        None if void => Type::scalar(Base::Void),
        None if unsigned => Type::scalar(Base::Unsigned),
        None if char && !signed => Type::scalar(Base::Char),
        None if signed || char || integer => Type::scalar(Base::Signed),
        Some(_) | None => return None,
    };
    ty.base_volatile |= volatile;
    Some(ty)
}

/// Whether a macro among specifiers stands for an attribute, as the kernel's `__user` and
/// `__init` do: a name without arguments that starts with two underscores and has no
/// capitals.
fn attribute_like(spec: SyntaxNode<'_>) -> bool {
    let text = spec.first_token().map_or(&b""[..], |t| t.text());
    spec.child(TOKEN_TREE).is_none() && text.starts_with(b"__") && !text.iter().any(u8::is_ascii_uppercase)
}

/// The types of the standard library whose signedness is fixed by the standard.
fn standard_type(name: &[u8]) -> Option<Base<'static>> {
    let unsigned = [
        &b"size_t"[..],
        b"uint8_t",
        b"uint16_t",
        b"uint32_t",
        b"uint64_t",
        b"uint_least8_t",
        b"uint_least16_t",
        b"uint_least32_t",
        b"uint_least64_t",
        b"uint_fast8_t",
        b"uint_fast16_t",
        b"uint_fast32_t",
        b"uint_fast64_t",
        b"uintmax_t",
        b"uintptr_t",
    ];
    let signed = [&b"ptrdiff_t"[..], b"int8_t", b"int16_t", b"int32_t", b"int64_t", b"intmax_t", b"intptr_t"];
    if unsigned.contains(&name) {
        Some(Base::Unsigned)
    } else if signed.contains(&name) {
        Some(Base::Signed)
    } else {
        None
    }
}

/// The type of an expression, where the file shows it: a name, a field, a subscript, a
/// dereference, an address or a literal.
#[must_use]
pub fn type_of<'a>(scopes: &Scopes<'a>, expr: SyntaxNode<'a>) -> Option<Type<'a>> {
    let expr = unparen(expr);
    let kind = expr.kind();
    if kind == NAME_REF {
        let decl = scopes.decl_of(expr)?;
        if !(decl.is_object() || decl.kind == DeclKind::Enumerator) {
            return None;
        }
        return decl_type(scopes, &decl);
    }
    if kind == FIELD_EXPR {
        let object = expr.first_child()?;
        let arrow = expr.child_token(ARROW).is_some();
        let outer = type_of(scopes, object)?;
        let record = if arrow { outer.pointee()? } else { outer };
        let Base::Record(Some(definition)) = record.base else { return None };
        if !record.derived.is_empty() {
            return None;
        }
        let name = expr.last_token()?;
        let field = scopes.field(definition, name.text())?;
        let mut ty = decl_type(scopes, &field)?;
        ty.through_volatile |= record.is_volatile();
        return Some(ty);
    }
    if kind == INDEX_EXPR {
        return type_of(scopes, expr.first_child()?)?.pointee();
    }
    if kind == PREFIX_EXPR {
        let operand = expr.first_child()?;
        if expr.child_token(STAR).is_some() {
            return type_of(scopes, operand)?.pointee();
        }
        if expr.child_token(AMP).is_some() {
            let mut ty = type_of(scopes, operand)?;
            ty.derived.insert(0, Derived::Pointer { volatile: false });
            ty.through_volatile = false;
            return Some(ty);
        }
        return None;
    }
    if kind == LITERAL {
        let token = expr.first_token()?;
        return match token.kind() {
            k if k == INT_LITERAL => {
                let (_, _, unsigned) = int_literal(token.text())?;
                Some(Type::scalar(if unsigned { Base::Unsigned } else { Base::Signed }))
            }
            k if k == FLOAT_LITERAL => Some(Type::scalar(Base::Floating)),
            k if k == STRING_LITERAL => {
                Some(Type { derived: vec![Derived::Array], ..Type::scalar(Base::Char) })
            }
            _ => None,
        };
    }
    None
}

/// The width and signedness of an integer variable whose declaration spells its type with
/// keywords, or with a type name of the standard library of fixed width, and no pointer or
/// array: `unsigned char c`, `short s`, `uint8_t b`. `long` counts as 32 bits, the least
/// the standard gives it, with [`IntWidth::long`] set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IntWidth {
    pub(crate) bits: u32,
    pub(crate) unsigned: bool,
    /// `char` without `signed` or `unsigned`.
    pub(crate) plain_char: bool,
    /// `long` or `long long`, `size_t`, or a type name of the standard library of 64 bits.
    pub(crate) long: bool,
}

/// The [`IntWidth`] of a variable or parameter, if its declaration shows it.
pub(crate) fn int_width(decl: &Decl<'_>) -> Option<IntWidth> {
    if !decl.certain() || !decl.is_object() {
        return None;
    }
    if !derivations(decl.declarator?)?.is_empty() {
        return None;
    }
    specifiers_width(decl.specifiers?)
}

/// The [`IntWidth`] that specifiers name, as for [`int_width`].
pub(crate) fn specifiers_width(specifiers: SyntaxNode<'_>) -> Option<IntWidth> {
    let (mut unsigned, mut signed, mut char, mut short, mut longs, mut int) =
        (false, false, false, false, 0, false);
    let mut named = None;
    for element in specifiers.elements() {
        match element {
            Element::Token(t) => {
                let kind = t.kind();
                if kind == UNSIGNED_KW {
                    unsigned = true;
                } else if kind == SIGNED_KW {
                    signed = true;
                } else if kind == CHAR_KW {
                    char = true;
                } else if kind == SHORT_KW {
                    short = true;
                } else if kind == LONG_KW {
                    longs += 1;
                } else if kind == INT_KW {
                    int = true;
                } else if !(QUALIFIERS.contains(kind) || STORAGE.contains(kind) || kind == CONST_KW) {
                    return None;
                }
            }
            Element::Node(n) if n.kind() == TYPEDEF_NAME && named.is_none() => named = Some(n),
            Element::Node(n) if n.kind() == ATTRIBUTE_SPEC => {}
            Element::Node(_) => return None,
        }
    }
    if let Some(name) = named {
        if unsigned || signed || char || short || longs > 0 || int {
            return None;
        }
        let (bits, unsigned, long) = match name.text() {
            b"uint8_t" => (8, true, false),
            b"int8_t" => (8, false, false),
            b"uint16_t" => (16, true, false),
            b"int16_t" => (16, false, false),
            b"uint32_t" => (32, true, false),
            b"int32_t" => (32, false, false),
            b"uint64_t" | b"size_t" => (64, true, true),
            b"int64_t" => (64, false, true),
            _ => return None,
        };
        return Some(IntWidth { bits, unsigned, plain_char: false, long });
    }
    if char {
        if short || longs > 0 || int {
            return None;
        }
        return Some(IntWidth { bits: 8, unsigned, plain_char: !unsigned && !signed, long: false });
    }
    if short {
        return (longs == 0).then_some(IntWidth { bits: 16, unsigned, plain_char: false, long: false });
    }
    if !(unsigned || signed || longs > 0 || int) {
        return None;
    }
    Some(IntWidth { bits: 32, unsigned, plain_char: false, long: longs > 0 })
}
