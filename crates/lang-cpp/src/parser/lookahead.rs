//! Decisions that need more than the next token: whether a name is a type, whether a
//! statement declares something, whether `(` starts a cast, whether parentheses after a
//! declarator hold parameters or the arguments of a constructor, and what a name among
//! specifiers is. Scans look at token kinds without building anything and jump over
//! brackets with the closers the lexer matched and over template arguments with the `>`
//! that [`names::match_angles`](super::names::match_angles) paired, so each stays within
//! the construct it looks at, and their number is bounded per token.
//!
//! The rules, in file mode, where macros and headers are unknown:
//!
//! - A name is a type if the file declared it as one, or used it as the type of a
//!   declaration, or as a template, if it ends in `_t`, or if it is one of a few common
//!   type names. A name declared both ways counts as a type, as `Expr` in `Expr *Expr`.
//! - A statement declares something if it starts with a specifier keyword other than a
//!   functional cast such as `unsigned(x)`, or with a name (qualified, with template
//!   arguments or not) followed by another name, by a qualifier, or by `*`, `&` or `&&` and
//!   then a name and what can end a declarator: `;`, `=`, `,`, `[`, `{`, `:` or `)`, and
//!   for a pointer also `(`. A name the file declared as a value, or written as a constant
//!   (`kName`), does not start one with `*` or `&`, but two names in a row always declare.
//! - Parentheses right after the name of a declarator hold parameters if what follows the
//!   `)` can only follow parameters, such as `{`, `const`, `override`, `noexcept` or `->`.
//!   Otherwise they hold arguments if a literal or an operator such as `.`, `->` or `+`
//!   stands in them outside nested brackets and default arguments. Otherwise they hold
//!   parameters if they are empty, start with `...`, a keyword that starts a type, `[[` or
//!   `this` and a type, or a name followed by a name, `*`, `&`, `&&` or `...`. They hold
//!   arguments if they start with a name the file declared as a value, or that is written
//!   as a constant (`kName` or `NAME`), or with a call. A single unknown name is a type
//!   outside functions and a variable inside them, where
//!   `std::lock_guard<std::mutex> lock(mutex_);` is common and local function declarations
//!   are not. The most vexing parse, `T x(U());`, declares a function, as the standard says,
//!   when `U` is a type the file declared; `T x(U(y));` and `T x(f(), g())` are read as
//!   variables with arguments, which is what authors almost always mean, although the
//!   standard reads function declarations where the names are types.
//! - `(` starts a cast if a type keyword follows, or a type name and `)`, or a name, `*`,
//!   `&` and `)`, or `(T)` with an operand after it that could not continue an expression.
//! - Among specifiers, see [`name_role`].

use tx0_syntax::{SyntaxKind, TokenSet};

use super::P;
use super::names::{self, Ctx};
use crate::kind::*;

/// Keywords that start declaration specifiers.
pub(super) const SPECIFIER_START: TokenSet =
    STORAGE.union(TYPE_KEYWORDS).union(QUALIFIERS).union(TokenSet::new(&[
        STRUCT_KW,
        UNION_KW,
        CLASS_KW,
        ENUM_KW,
        TYPENAME_KW,
        DECLTYPE_KW,
        TYPEOF_KW,
        ALIGNAS_KW,
        ATTRIBUTE_KW,
        DECLSPEC_KW,
    ]));

/// Keywords that start a type name: specifiers without storage classes.
pub(super) const TYPE_START: TokenSet = TYPE_KEYWORDS.union(QUALIFIERS).union(TokenSet::new(&[
    STRUCT_KW,
    UNION_KW,
    CLASS_KW,
    ENUM_KW,
    TYPENAME_KW,
    DECLTYPE_KW,
    TYPEOF_KW,
    ATTRIBUTE_KW,
    ALIGNAS_KW,
]));

/// Tokens that start an operand and cannot continue an expression.
const OPERAND_ONLY: TokenSet = LITERALS.union(TokenSet::new(&[
    IDENT,
    TILDE,
    BANG,
    SIZEOF_KW,
    ALIGNOF_KW,
    BUILTIN_KW,
    EXTENSION_KW,
    REAL_KW,
    IMAG_KW,
    THIS_KW,
    NEW_KW,
    DELETE_KW,
    CAST_KW,
    TYPEID_KW,
    NOEXCEPT_KW,
    COLON2,
]));

/// Tokens that start an operand and could also continue an expression as an operator.
const OPERAND_OR_OPERATOR: TokenSet = TokenSet::new(&[L_PAREN, MINUS, PLUS, STAR, AMP, PLUS2, MINUS2, AMP2]);

/// Whether the identifier at `index` is known as a type or a template.
pub(super) fn is_type_name(p: &P<'_, '_>, index: usize) -> bool {
    let name = p.text_at(index);
    name.len() > 2 && name.ends_with(b"_t") || p.types.contains(name) || p.templates.contains(name)
}

/// Whether the identifier at `index` was declared as a value.
pub(super) fn is_value(p: &P<'_, '_>, index: usize) -> bool {
    let name = p.text_at(index);
    p.values.contains(name) && !p.types.contains(name)
}

/// Whether a name looks like an attribute macro: it starts with two underscores, or is
/// written in capitals, such as `__init` or `LLVM_ABI`.
pub(super) fn looks_like_attribute(p: &P<'_, '_>, index: usize) -> bool {
    let name = p.text_at(index);
    name.starts_with(b"__") || all_caps(name) || QUALIFIER_MACROS.contains(&name)
}

/// Macros and keywords of nullability, which stand where qualifiers do.
const QUALIFIER_MACROS: [&[u8]; 6] = [
    b"absl_nonnull",
    b"absl_nullable",
    b"absl_nullability_unknown",
    b"_Nonnull",
    b"_Nullable",
    b"_Null_unspecified",
];

/// Whether the name at `index` is a macro or keyword of nullability, see
/// [`QUALIFIER_MACROS`].
pub(super) fn is_qualifier_macro(p: &P<'_, '_>, index: usize) -> bool {
    p.kind_at(index) == IDENT && QUALIFIER_MACROS.contains(&p.text_at(index))
}

fn all_caps(name: &[u8]) -> bool {
    name.len() > 1
        && name.iter().any(u8::is_ascii_uppercase)
        && name.iter().all(|&b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

/// Whether a name is written as a constant: `kName` or `NAME`.
fn looks_like_constant(p: &P<'_, '_>, index: usize) -> bool {
    let name = p.text_at(index);
    matches!(name, [b'k', second, ..] if second.is_ascii_uppercase()) || all_caps(name) && name.len() > 1
}

/// What kind of declarator follows specifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Spec {
    /// A declaration, whose declarators have names.
    Named,
    /// A parameter, whose declarator may lack a name.
    Param,
    /// A type name, without a declarator name.
    Abstract,
}

/// What a name among the specifiers of a declaration is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    /// The type, as a `TYPEDEF_NAME`.
    Type,
    /// A macro that is not the type, as a `MACRO_SPECIFIER`, with its arguments if any.
    Macro,
    /// The name of the declarator: the specifiers end before it.
    Declarator,
}

/// What the name at `index` is among specifiers, given whether a type has been seen and
/// whether the declaration can do without a declarator, as a type name can.
///
/// - A name that names a constructor or destructor is the declarator: `A::A(`, `A::~A`,
///   `A::operator`, and `A(` in the body of class `A`.
/// - After the type, a qualified name, or one with template arguments, is the declarator,
///   as in `void A::f()`; a plain name is the declarator unless it looks like an attribute
///   macro and a name follows, as in `int x __read_mostly` or `void LLVM_ATTRIBUTE_USED f()`.
/// - Before the type, a name followed by another name, `*`, `&`, `&&`, `...`, `::*`, a
///   qualifier or `operator` is the type; a plain name that looks like an attribute macro
///   before something that can be the type is a macro, as in `LLVM_ABI void f();`.
/// - A name followed by a type keyword is a macro, except before `auto`, as in
///   `std::integral auto x`.
/// - A name followed by `(` is the type if `*`, `&` or `^` follows, as in `T (*f)(int)`,
///   and a macro if a name, a star or a specifier follows the closing parenthesis, as in
///   `DECLARE_FOO(x) int y;`.
/// - Otherwise the name is the declarator, or in a type name without a declarator, the
///   type.
pub(super) fn name_role(p: &P<'_, '_>, index: usize, typed: bool, spec: Spec) -> Role {
    let Some(scan) = names::scan_name(p, index, Ctx::Type) else { return Role::Declarator };
    let single = !scan.qualified && !scan.template && p.kind_at(index) == IDENT;
    let next = p.kind_at(scan.end);
    if spec == Spec::Abstract {
        if typed && next == COLON2 && p.kind_at(scan.end + 1) == STAR {
            // A pointer to member, as in `int S::*`.
            return Role::Declarator;
        }
        if !single {
            return if typed { Role::Macro } else { Role::Type };
        }
        return simple_role(p, index, typed, true);
    }
    // A parameter without a name: its type alone, as in `f(size_t, Foo<int>)`.
    if spec == Spec::Param
        && !typed
        && (matches!(next, COMMA | R_PAREN | EQ | GT | DOT3)
            || next == L_BRACK && p.kind_at(scan.end + 1) != L_BRACK
            // An abstract function type, as in the `Widget()` of `Widget w(Widget());`.
            || next == L_PAREN && p.kind_at(scan.end + 1) == R_PAREN)
    {
        return Role::Type;
    }
    // Constructors, destructors and operators of a class, named in or out of it.
    if !typed {
        if next == COLON2 && matches!(p.kind_at(scan.end + 1), TILDE | OPERATOR_KW) {
            return Role::Declarator;
        }
        if next == L_PAREN
            && let Some(previous) = scan.previous
            && p.text_at(previous) == p.text_at(scan.last)
            && !scan.template
        {
            return Role::Declarator;
        }
        if single && next == L_PAREN && p.classes.last().is_some_and(|class| *class == p.text_at(index)) {
            return Role::Declarator;
        }
    }
    if single {
        return simple_role(p, index, typed, false);
    }
    if typed {
        return Role::Declarator;
    }
    match next {
        IDENT | STAR | AMP | AMP2 | DOT3 | COLON2 | OPERATOR_KW | COLON => Role::Type,
        L_PAREN if matches!(p.kind_at(scan.end + 1), STAR | AMP | AMP2 | CARET | COLON2) => Role::Type,
        L_PAREN => Role::Declarator,
        L_BRACK if p.kind_at(scan.end + 1) == L_BRACK => Role::Type,
        _ if TYPE_KEYWORDS.contains(next) => {
            if next == AUTO_KW {
                Role::Type
            } else {
                Role::Macro
            }
        }
        _ if QUALIFIERS.contains(next)
            || STORAGE.contains(next)
            || matches!(next, ATTRIBUTE_KW | DECLSPEC_KW) =>
        {
            Role::Type
        }
        _ => Role::Declarator,
    }
}

/// [`name_role`] for a plain identifier: the rules of C, with C++'s references, packs
/// and constrained `auto`.
#[allow(clippy::too_many_lines, reason = "one rule per shape, which reads best in one piece")]
fn simple_role(p: &P<'_, '_>, index: usize, typed: bool, abstract_only: bool) -> Role {
    let next = p.kind_at(index + 1);
    if abstract_only {
        // No declarator can follow: the name is the type, or a macro beside it.
        let macro_before = match next {
            IDENT => !is_type_name(p, index) || is_type_name(p, index + 1),
            _ => {
                TYPE_KEYWORDS.contains(next) && next != AUTO_KW
                    || matches!(next, STRUCT_KW | UNION_KW | CLASS_KW | ENUM_KW | TYPEOF_KW)
            }
        };
        return if typed || macro_before { Role::Macro } else { Role::Type };
    }
    match next {
        IDENT => {
            if !typed && is_type_name(p, index) {
                Role::Type
            } else if !typed && is_type_name(p, index + 1) && looks_like_attribute(p, index) {
                Role::Macro
            } else if typed {
                if declarator_in_run(p, index) == index { Role::Declarator } else { Role::Macro }
            } else if p.kind_at(index + 2) == L_PAREN && macro_params_ahead(p, index + 2) {
                // The next name is the name of a function.
                if looks_like_attribute(p, index) { Role::Macro } else { Role::Type }
            } else if looks_like_attribute(p, index) && can_be_type(p, index + 1) {
                Role::Macro
            } else {
                Role::Type
            }
        }
        COLON2 if p.kind_at(index + 2) == STAR => {
            if typed {
                Role::Declarator
            } else {
                Role::Type
            }
        }
        STAR | AMP | AMP2 => {
            if typed {
                Role::Macro
            } else {
                Role::Type
            }
        }
        DOT3 | OPERATOR_KW => {
            if typed {
                Role::Declarator
            } else if next == OPERATOR_KW && looks_like_attribute(p, index) {
                Role::Macro
            } else {
                Role::Type
            }
        }
        // A macro before a destructor, as in `LLVM_ABI ~Emitter();`.
        TILDE if !typed => Role::Macro,
        // A parenthesized declarator, as in `T (*f)(void)` or `T (&)[N]`.
        L_PAREN if !typed && matches!(p.kind_at(index + 2), STAR | CARET | AMP | AMP2) => Role::Type,
        // The same after the type makes the name before it a macro, as in
        // `__u8 __user (*p)[4]`.
        L_PAREN if typed && paren_declarator_at(p, index + 1) => Role::Macro,
        L_PAREN if !typed && member_pointer_in_parens(p, index + 1) => {
            // A pointer to member in parentheses, as in `R (C::*pm)()`.
            Role::Type
        }
        L_PAREN => {
            let Some(closer) = p.closer(index + 1) else { return Role::Declarator };
            let after = p.kind_at(closer + 1);
            if after == IDENT && looks_like_attribute(p, closer + 1) && p.kind_at(closer + 2) == L_BRACE {
                // A function made by a macro, with an attribute macro before its body, as in
                // `TEST(Mutex, Bug) ABSL_NO_THREAD_SAFETY_ANALYSIS {`.
                return Role::Declarator;
            }
            if !typed && after == L_BRACK && p.kind_at(closer + 2) == L_BRACK {
                // Attributes follow, which start declarations but never end them.
                return Role::Macro;
            }
            if !typed && matches!(after, CONST_KW | VOLATILE_KW) {
                // `const` and a type after the parenthesis start the rest of the specifiers,
                // as in `ATTRIBUTE_ALIGNED(64) const juint table[]`; a function's `const` is
                // followed by its body, `;` or other qualifiers.
                let next = p.kind_at(closer + 2);
                if TYPE_KEYWORDS.contains(next)
                    || next == IDENT
                        && !looks_like_attribute(p, closer + 2)
                        && !is_virt_specifier(p, closer + 2)
                {
                    return Role::Macro;
                }
            }
            let specifier_after = matches!(after, IDENT | STAR | AMP | AMP2 | COLON2)
                || SPECIFIER_START.contains(after)
                    && !matches!(after, ATTRIBUTE_KW | DECLSPEC_KW | CONST_KW | VOLATILE_KW);
            // Nothing follows a function declarator but qualifiers and attributes, so a
            // star or a plain name after the parenthesis makes it a macro.
            if after == STAR
                || after == IDENT && !looks_like_attribute(p, closer + 1) && !is_virt_specifier(p, closer + 1)
            {
                return Role::Macro;
            }
            let params = macro_params_ahead(p, index + 1);
            let attribute_last = typed
                && !params
                && p.text_at(index).starts_with(b"__")
                && matches!(after, SEMICOLON | COMMA | EQ);
            if specifier_after && !params && !is_virt_specifier(p, closer + 1) || attribute_last {
                Role::Macro
            } else {
                Role::Declarator
            }
        }
        // After a type, a name at the end of its line ends the declaration, whose `;` is
        // missing, rather than being a macro before what starts the next one.
        _ if typed && p.newline_before(index + 1) && KEYWORDS.contains(next) => Role::Declarator,
        AUTO_KW if !typed => Role::Type,
        _ if TYPE_KEYWORDS.contains(next)
            || matches!(next, STRUCT_KW | UNION_KW | CLASS_KW | ENUM_KW | TYPEOF_KW | TYPENAME_KW) =>
        {
            Role::Macro
        }
        ATTRIBUTE_KW | DECLSPEC_KW if typed => {
            // A name followed by attributes: the declarator, unless a name or star follows
            // them, as in `int ret __attribute__((unused)) = 0;`.
            let mut at = index + 1;
            while matches!(p.kind_at(at), ATTRIBUTE_KW | DECLSPEC_KW) {
                match p.closer(at + 1) {
                    Some(closer) => at = closer + 1,
                    None => return Role::Declarator,
                }
            }
            if matches!(p.kind_at(at), IDENT | STAR) { Role::Macro } else { Role::Declarator }
        }
        _ if QUALIFIERS.contains(next)
            || STORAGE.contains(next)
            || matches!(next, ATTRIBUTE_KW | DECLSPEC_KW | ALIGNAS_KW) =>
        {
            if typed || looks_like_attribute(p, index) && !is_type_name(p, index) {
                Role::Macro
            } else {
                Role::Type
            }
        }
        L_BRACK if p.kind_at(index + 2) == L_BRACK && !typed => Role::Type,
        // The type of an unnamed bit-field, as in `u8 :1;`.
        COLON if !typed => Role::Type,
        _ => Role::Declarator,
    }
}

/// Whether the token at `index` is `override` or `final`.
pub(super) fn is_virt_specifier(p: &P<'_, '_>, index: usize) -> bool {
    p.is_word(index, b"override") || p.is_word(index, b"final")
}

/// Of a run of names after the type, the one that is the declarator: the last if it is
/// followed by parameters, as in `void LLVM_ATTRIBUTE_USED f(void)`, and otherwise the
/// first that does not look like an attribute macro, as in `int x __read_mostly`, or the
/// last.
fn declarator_in_run(p: &P<'_, '_>, start: usize) -> usize {
    let mut at = start;
    let mut first_plain = None;
    for _ in 0..8 {
        if first_plain.is_none() && !looks_like_attribute(p, at) && !is_virt_specifier(p, at) {
            first_plain = Some(at);
        }
        match p.kind_at(at + 1) {
            IDENT if !is_virt_specifier(p, at + 1) => at += 1,
            L_PAREN if macro_params_ahead(p, at + 1) => {
                return match first_plain {
                    Some(plain) if looks_like_attribute(p, at) => plain,
                    _ => at,
                };
            }
            _ => break,
        }
    }
    first_plain.unwrap_or(at)
}

/// Whether the parenthesis at `open` holds parameter declarations rather than the
/// arguments of a macro: it is empty, or starts with `...`, a specifier keyword, or a name
/// followed by a name, a star, a reference or a parenthesis, and holds only names,
/// keywords, stars, references, `::`, `<`, `>`, `=`, commas, literals and brackets.
pub(super) fn macro_params_ahead(p: &P<'_, '_>, open: usize) -> bool {
    let first = p.kind_at(open + 1);
    let Some(closer) = p.closer(open) else { return false };
    let mut at = open + 1;
    while at < closer {
        match p.kind_at(at) {
            L_PAREN | L_BRACK | L_BRACE => at = p.closer(at).unwrap_or(closer),
            IDENT | STAR | COMMA | DOT3 | AMP | AMP2 | COLON2 | LT | GT | EQ => {}
            kind if KEYWORDS.contains(kind) || LITERALS.contains(kind) => {}
            _ => return false,
        }
        at += 1;
    }
    match first {
        R_PAREN | DOT3 => true,
        IDENT | COLON2 => match names::scan_name(p, open + 1, Ctx::Type) {
            Some(scan) => match p.kind_at(scan.end) {
                IDENT | STAR | AMP | AMP2 | DOT3 => true,
                L_PAREN => p.kind_at(scan.end + 1) == STAR,
                COMMA | R_PAREN => is_type_name(p, scan.last) || scan.template || scan.qualified,
                _ => false,
            },
            None => false,
        },
        _ => SPECIFIER_START.contains(first) || first == L_BRACK && p.kind_at(open + 2) == L_BRACK,
    }
}

/// What the parenthesis after a declarator holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Parens {
    Params,
    Args,
    /// A single name that is neither known as a type nor as a value.
    Unknown,
}

/// Whether the parenthesis at `open`, right after the name of a declarator, holds
/// parameters or the arguments of a constructor, see the module documentation.
pub(super) fn parens_after_declarator(p: &P<'_, '_>, open: usize) -> Parens {
    let Some(closer) = p.closer(open) else { return Parens::Params };
    let after = p.kind_at(closer + 1);
    let only_after_params = matches!(
        after,
        L_BRACE
            | CONST_KW
            | VOLATILE_KW
            | NOEXCEPT_KW
            | ARROW
            | THROW_KW
            | REQUIRES_KW
            | TRY_KW
            | ATTRIBUTE_KW
    ) || is_virt_specifier(p, closer + 1)
        || after == EQ && matches!(p.kind_at(closer + 2), DEFAULT_KW | DELETE_KW)
        || after == EQ && p.kind_at(closer + 2) == INT_LITERAL && p.kind_at(closer + 3) == SEMICOLON
        || after == COLON && p.kind_at(closer + 2) == IDENT && p.kind_at(closer + 3) == L_PAREN;
    if only_after_params {
        return Parens::Params;
    }
    if holds_expression(p, open, closer) {
        return Parens::Args;
    }
    let first = p.kind_at(open + 1);
    match first {
        R_PAREN | DOT3 => Parens::Params,
        // An explicit object parameter, as in `(this Self&& self)`, not `(this, 0)`.
        THIS_KW => {
            if matches!(p.kind_at(open + 2), IDENT | COLON2) || TYPE_START.contains(p.kind_at(open + 2)) {
                Parens::Params
            } else {
                Parens::Args
            }
        }
        L_BRACK if p.kind_at(open + 2) == L_BRACK => Parens::Params,
        _ if SPECIFIER_START.contains(first) => Parens::Params,
        IDENT | COLON2 => name_in_parens(p, open + 1),
        _ => Parens::Args,
    }
}

/// Whether the parentheses from `open` to `closer` hold what only an expression can:
/// outside nested brackets and template arguments, and before any `=` of a default
/// argument, a literal or an operator such as `.`, `->`, `+` or `!`.
fn holds_expression(p: &P<'_, '_>, open: usize, closer: usize) -> bool {
    let mut at = open + 1;
    let mut default = false;
    while at < closer {
        match p.kind_at(at) {
            L_PAREN | L_BRACK | L_BRACE => at = p.closer(at).unwrap_or(closer),
            LT => {
                if let Some((gt, _)) = p.angle(at) {
                    at = gt;
                }
            }
            COMMA => default = false,
            EQ => default = true,
            _ if default => {}
            INT_LITERAL | FLOAT_LITERAL | CHAR_LITERAL | STRING_LITERAL | TRUE_KW | FALSE_KW | NULLPTR_KW
            | DOT | ARROW | PLUS | MINUS | BANG | TILDE | SLASH | PERCENT | QUESTION | EQ2 | NEQ | PIPE
            | PIPE2 | CARET | PLUS2 | MINUS2 | NEW_KW | SIZEOF_KW | CAST_KW | THIS_KW => return true,
            _ => {}
        }
        at += 1;
    }
    false
}

/// [`parens_after_declarator`] for parentheses that start with a name at `at`.
fn name_in_parens(p: &P<'_, '_>, at: usize) -> Parens {
    let Some(scan) = names::scan_name(p, at, Ctx::Expr) else { return Parens::Args };
    // Templates are not counted as types here, since many are functions.
    let name = p.text_at(scan.last);
    let known_type = p.types.contains(name) || name.len() > 2 && name.ends_with(b"_t");
    let next = p.kind_at(scan.end);
    if !known_type
        && !matches!(next, IDENT | STAR | AMP | AMP2)
        && (is_value(p, scan.last) || looks_like_constant(p, scan.last))
    {
        return Parens::Args;
    }
    match next {
        IDENT | DOT3 => Parens::Params,
        COLON2 if p.kind_at(scan.end + 1) == STAR => Parens::Params,
        STAR | AMP | AMP2 => {
            if known_type {
                return Parens::Params;
            }
            // A pointer or reference parameter: stars, references and qualifiers, then a
            // name, a declarator in parentheses or the end of the parameter.
            let mut at = scan.end;
            while matches!(p.kind_at(at), STAR | AMP | AMP2)
                || QUALIFIERS.contains(p.kind_at(at))
                || is_qualifier_macro(p, at)
            {
                at += 1;
            }
            if matches!(p.kind_at(at), COMMA | R_PAREN | DOT3)
                || p.kind_at(at) == IDENT
                    && (matches!(p.kind_at(at + 1), COMMA | R_PAREN | EQ | L_BRACK)
                        || p.kind_at(at + 1) == IDENT && looks_like_attribute(p, at + 1))
                || p.kind_at(at) == L_PAREN && matches!(p.kind_at(at + 1), STAR | AMP)
            {
                Parens::Params
            } else {
                Parens::Args
            }
        }
        _ if QUALIFIERS.contains(next) => Parens::Params,
        // `T x(U());`, the most vexing parse: `U()` is a function type, if `U` is a type.
        L_PAREN if p.kind_at(scan.end + 1) == R_PAREN => {
            if p.kind_at(scan.end + 2) == R_PAREN && known_type {
                Parens::Params
            } else {
                Parens::Args
            }
        }
        L_PAREN if p.kind_at(scan.end + 1) == STAR => Parens::Params,
        COMMA | R_PAREN => {
            if known_type {
                Parens::Params
            } else {
                Parens::Unknown
            }
        }
        L_BRACK if known_type => Parens::Params,
        _ => Parens::Args,
    }
}

/// Whether the name at `index` is followed by what makes it a specifier rather than a
/// declarator: another name, a star, a reference or a specifier keyword.
fn can_be_type(p: &P<'_, '_>, index: usize) -> bool {
    let next = p.kind_at(index + 1);
    matches!(next, IDENT | STAR | AMP | AMP2 | COLON2 | LT) || SPECIFIER_START.contains(next)
}

/// Whether a declaration starts at the current token, in a block.
pub(super) fn at_declaration(p: &P<'_, '_>) -> bool {
    let at = p.pos();
    match p.kind_at(at) {
        EXTENSION_KW => declaration_at(p, at + 1),
        ATOMIC_KW | TYPEOF_KW => true,
        _ => declaration_at(p, at),
    }
}

fn declaration_at(p: &P<'_, '_>, at: usize) -> bool {
    let kind = p.kind_at(at);
    if kind == DECLTYPE_KW {
        // `decltype(x) y;`, or `decltype(x)::f();`.
        return p.closer(at + 1).is_some_and(|closer| match p.kind_at(closer + 1) {
            COLON2 => {
                names::scan_name(p, at, Ctx::Expr).is_some_and(|scan| declarator_after_type(p, scan.end))
            }
            kind => matches!(kind, IDENT | STAR | AMP | AMP2 | L_BRACK) || QUALIFIERS.contains(kind),
        });
    }
    if TYPE_KEYWORDS.contains(kind) && matches!(p.kind_at(at + 1), L_PAREN | L_BRACE) {
        // A functional cast, as in `unsigned(x) < n` or `int{}`, unless a declarator in
        // parentheses follows, as in `void (*f)(int);`.
        return p.kind_at(at + 1) == L_PAREN
            && (paren_declarator_at(p, at + 1) || member_pointer_in_parens(p, at + 1));
    }
    if kind == TYPENAME_KW {
        // `typename T::type x;`, but not the functional cast `typename T::fn{}(x);`.
        return names::scan_name(p, at + 1, Ctx::Type).is_none_or(|scan| {
            !matches!(p.kind_at(scan.end), L_BRACE | L_PAREN) || paren_declarator_at(p, scan.end)
        });
    }
    if SPECIFIER_START.contains(kind) {
        return true;
    }
    if kind == L_BRACK && p.kind_at(at + 1) == L_BRACK {
        // An attribute, then a declaration or a statement.
        return p.closer(at).is_some_and(|closer| declaration_at(p, closer + 1));
    }
    matches!(kind, IDENT | COLON2) && name_starts_declaration(p, at)
}

/// Whether a declaration starts with the name at `at`, see the module documentation.
pub(super) fn name_starts_declaration(p: &P<'_, '_>, at: usize) -> bool {
    let Some(scan) = names::scan_name(p, at, Ctx::Expr) else { return false };
    let single = !scan.qualified && !scan.template;
    let next = p.kind_at(scan.end);
    // A value, or a name written as a constant, multiplies or takes an address, but two
    // names in a row declare whatever the first was declared as elsewhere.
    if single && next != IDENT && (is_value(p, at) || matches!(p.text_at(at), [b'k', b'A'..=b'Z', ..])) {
        return false;
    }
    if single && is_type_name(p, at) {
        return match next {
            L_PAREN => paren_declarator_at(p, at + 1),
            _ => declarator_after_type(p, scan.end),
        };
    }
    match next {
        // Not a macro statement before a label, or before a call on the next line, nor a
        // macro on a line of its own before the next statement.
        IDENT => {
            if single {
                p.kind_at(scan.end + 1) != COLON && !p.newline_before(scan.end)
            } else {
                declarator_after_type(p, scan.end)
            }
        }
        STAR | AMP | AMP2 => declarator_after_type(p, scan.end),
        COLON2 if p.kind_at(scan.end + 1) == STAR => true,
        L_PAREN if single => {
            let Some(closer) = p.closer(at + 1) else { return false };
            if p.newline_before(closer + 1) {
                // A loop macro and its body on the next line.
                return false;
            }
            match p.kind_at(closer + 1) {
                IDENT => matches!(p.kind_at(closer + 2), SEMICOLON | EQ | COMMA | L_BRACK),
                STAR => pointer_declarator_ahead(p, closer + 1),
                // A macro that declares, with an initializer, as in
                // `DECLARE_BITMAP(map, N) = { 0 };`.
                EQ => p.kind_at(closer + 2) == L_BRACE,
                _ => false,
            }
        }
        L_PAREN => paren_declarator_at(p, scan.end),
        L_BRACK if p.kind_at(scan.end + 1) == L_BRACK => true,
        _ => {
            QUALIFIERS.contains(next)
                || (TYPE_KEYWORDS.contains(next) || STORAGE.contains(next)) && single
                || matches!(next, STRUCT_KW | UNION_KW | ENUM_KW | CLASS_KW | ATTRIBUTE_KW) && single
        }
    }
}

/// Whether a parenthesized declarator of a pointer or reference starts at the `(` at
/// `open`, as in `void (*f)(int);` or `int (&a)[4] = b;`: `*`, `&`, `&&` or `^`, a name and
/// `)`, then `(`, `[`, `;`, `=` or `)`.
pub(super) fn paren_declarator_at(p: &P<'_, '_>, open: usize) -> bool {
    let Some(closer) = p.closer(open) else { return false };
    let mut at = open + 1;
    if !matches!(p.kind_at(at), STAR | AMP | AMP2 | CARET) {
        return false;
    }
    while matches!(p.kind_at(at), STAR | AMP | AMP2 | CARET)
        || QUALIFIERS.contains(p.kind_at(at))
        || is_qualifier_macro(p, at)
    {
        at += 1;
    }
    p.kind_at(at) == IDENT
        && at + 1 == closer
        && matches!(p.kind_at(closer + 1), L_PAREN | L_BRACK | SEMICOLON | EQ | R_PAREN)
}

/// Whether a parenthesized pointer to member starts at the `(` at `open`, as in
/// `void (C::*m)() = &C::f;`.
fn member_pointer_in_parens(p: &P<'_, '_>, open: usize) -> bool {
    names::scan_name(p, open + 1, Ctx::Type)
        .is_some_and(|scan| p.kind_at(scan.end) == COLON2 && p.kind_at(scan.end + 1) == STAR)
}

/// Whether what follows a type at `at` is a declarator: a name, or stars, references and
/// qualifiers before a name, followed by what ends a declarator; or a qualifier.
fn declarator_after_type(p: &P<'_, '_>, mut at: usize) -> bool {
    let mut operators = false;
    let mut reference = false;
    loop {
        match p.kind_at(at) {
            STAR => operators = true,
            AMP | AMP2 => {
                operators = true;
                reference = true;
            }
            kind if QUALIFIERS.contains(kind) => return true,
            IDENT if operators && is_qualifier_macro(p, at) => {}
            _ => break,
        }
        at += 1;
    }
    match p.kind_at(at) {
        IDENT => {
            let next = p.kind_at(at + 1);
            if operators {
                // `a && f(x)` is a conjunction; a reference is not initialized with
                // parentheses in practice, while a pointer may be, as in `T* p(new T)`.
                matches!(
                    next,
                    SEMICOLON | EQ | COMMA | L_BRACK | L_BRACE | COLON | R_PAREN | ATTRIBUTE_KW | ASM_KW
                ) || next == L_PAREN && !reference
                    || next == IDENT && looks_like_attribute(p, at + 1)
            } else {
                !matches!(next, COLON2 | DOT | ARROW)
            }
        }
        L_BRACK => operators || p.kind_at(at + 1) == L_BRACK,
        L_PAREN => operators && matches!(p.kind_at(at + 1), STAR | AMP),
        _ => false,
    }
}

/// Whether stars from `at` on, possibly with qualifiers, lead to a name followed by what
/// ends a declarator: `;`, `=`, `,`, `[` or an attribute.
fn pointer_declarator_ahead(p: &P<'_, '_>, mut at: usize) -> bool {
    while p.kind_at(at) == STAR || QUALIFIERS.contains(p.kind_at(at)) {
        at += 1;
    }
    p.kind_at(at) == IDENT
        && (matches!(p.kind_at(at + 1), SEMICOLON | EQ | COMMA | L_BRACK | ATTRIBUTE_KW | ASM_KW)
            || p.kind_at(at + 1) == IDENT && looks_like_attribute(p, at + 1))
}

/// Whether a type name in parentheses starts at the `(` at `open`, for `sizeof`,
/// `alignof`, casts and compound literals. `operand_follows` asks, for `(T)` with `T` not
/// known as a type, that an operand follows that could not continue an expression, as for
/// casts.
pub(super) fn type_in_parens(p: &P<'_, '_>, open: usize, operand_follows: bool) -> bool {
    let first = p.kind_at(open + 1);
    if TYPE_KEYWORDS.contains(first) {
        // Not a functional cast, as in `(unsigned(x) + 1)`.
        return p.closer(open).is_some_and(|closer| only_type_tokens(p, open + 1, closer));
    }
    if first == TYPENAME_KW {
        // Not a functional cast, as in `(typename T::type{})`.
        return p.closer(open).is_some_and(|closer| {
            names::scan_name(p, open + 2, Ctx::Type).is_some_and(|scan| only_type_tokens(p, scan.end, closer))
        });
    }
    if TYPE_START.contains(first) && first != DECLTYPE_KW
        || matches!(first, STATIC_KW | REGISTER_KW | CONSTEXPR_KW | THREAD_LOCAL_KW)
    {
        return true;
    }
    if !matches!(first, IDENT | COLON2 | DECLTYPE_KW) {
        return false;
    }
    let Some(closer) = p.closer(open) else { return false };
    let Some(scan) = names::scan_name(p, open + 1, Ctx::Expr) else {
        // `decltype(x)` alone.
        return first == DECLTYPE_KW && p.closer(open + 2).is_some_and(|inner| inner + 1 == closer);
    };
    let single = !scan.qualified && !scan.template && first == IDENT;
    let second = p.kind_at(scan.end);
    match second {
        _ if TYPE_KEYWORDS.contains(second) || QUALIFIERS.contains(second) => {
            only_type_tokens(p, scan.end, closer)
        }
        STRUCT_KW | UNION_KW | ENUM_KW | CLASS_KW => looks_like_attribute(p, open + 1),
        R_PAREN => {
            let after = p.kind_at(closer + 1);
            // A qualified name is taken for a type if it has template arguments or its
            // last segment is capitalized, but not in `(std::numeric_limits<T>::max)()`.
            let known = is_type_name(p, scan.last)
                || scan.template
                || !single
                    && p.text_at(scan.last).first().is_some_and(u8::is_ascii_uppercase)
                    && !looks_like_constant(p, scan.last);
            if !operand_follows {
                return known;
            }
            if is_value(p, scan.last) && single {
                return false;
            }
            let operand_after_increment = matches!(after, PLUS2 | MINUS2)
                && matches!(p.kind_at(closer + 2), IDENT | L_PAREN | INT_LITERAL | FLOAT_LITERAL);
            after == L_BRACE && single
                || OPERAND_ONLY.contains(after)
                || known && OPERAND_OR_OPERATOR.contains(after)
                || operand_after_increment
                // A cast before another, as in `(i64)(int)n`.
                || after == L_PAREN && type_in_parens(p, closer + 1, false)
        }
        STAR | AMP | AMP2 | IDENT => only_type_tokens(p, scan.end, closer),
        L_PAREN => p.closer(scan.end).is_some_and(|inner| {
            if inner + 1 == closer {
                // A macro that makes a type, as in `(BS_VEC(int, 16)){}`.
                let after = p.kind_at(closer + 1);
                return single
                    && operand_follows
                    && (after == L_BRACE || OPERAND_ONLY.contains(after) && after != IDENT);
            }
            only_type_tokens(p, inner + 1, closer)
        }),
        L_BRACK => is_type_name(p, scan.last),
        _ => false,
    }
}

/// Whether the tokens from `at` to `end` can only be the rest of a type name: stars,
/// references, names, qualifiers and type keywords, ending with one of them.
fn only_type_tokens(p: &P<'_, '_>, mut at: usize, end: usize) -> bool {
    let mut stars = false;
    while at < end {
        match p.kind_at(at) {
            STAR | AMP | AMP2 => stars = true,
            // A name after a star multiplies, as in `(a * b)`, unless it is a macro at the
            // end, as in `(u32 * __force)`.
            IDENT if stars => {
                if at + 1 != end || !p.text_at(at).starts_with(b"__") {
                    return false;
                }
            }
            IDENT => {}
            DOT3 if at + 1 == end => {}
            kind if QUALIFIERS.contains(kind) || TYPE_KEYWORDS.contains(kind) => {}
            // Parameters or a size in an abstract declarator, as in `(T *(*)(int))`.
            L_PAREN | L_BRACK
                if (stars
                    || p.kind_at(at) == L_PAREN
                        && matches!(p.kind_at(at + 1), STAR | AMP | AMP2 | CARET))
                    && abstract_group(p, at) =>
            {
                match p.closer(at) {
                    Some(closer) if closer < end => at = closer,
                    _ => return false,
                }
                // Parameters may follow, as in `(int (*)(int))`.
                stars = true;
            }
            _ => return false,
        }
        at += 1;
    }
    true
}

/// Whether the bracket at `at` can be part of an abstract declarator: `(*`, a parameter
/// list that starts with a type, `[]` or `[` and a number.
fn abstract_group(p: &P<'_, '_>, at: usize) -> bool {
    let next = p.kind_at(at + 1);
    if p.kind_at(at) == L_BRACK {
        return matches!(next, R_BRACK | INT_LITERAL);
    }
    if matches!(next, STAR | AMP | AMP2) {
        // `(*)`, `(**const)`, `(&)` and the like: an abstract declarator has no name.
        let Some(closer) = p.closer(at) else { return false };
        return (at + 1..closer).all(|inner| {
            matches!(p.kind_at(inner), STAR | AMP | AMP2) || QUALIFIERS.contains(p.kind_at(inner))
        });
    }
    matches!(next, R_PAREN | DOT3) || TYPE_START.contains(next) || next == IDENT && is_type_name(p, at + 1)
}

/// Whether the template argument, or with `template` false the argument of a call to a
/// macro, that starts at the current token is a type.
///
/// In template arguments: a keyword that starts a type; a name alone, unless the file
/// declared it as a value or it is written as a constant; a name followed by `*`, `&` or
/// `&&` and the end of the argument; a name followed by a qualifier, or by parentheses that
/// hold parameters, as in `void(int)`, or `[]`. In macro arguments: a keyword that starts
/// a type, or a name followed by stars and the end of the argument.
pub(super) fn type_argument_ahead(p: &P<'_, '_>, template: bool) -> bool {
    let first = p.current();
    if TYPE_KEYWORDS.contains(first) && matches!(p.nth(1), L_PAREN | L_BRACE) {
        // A functional cast, as in `int(sizeof...(T))`, unless parameters follow, as in
        // `void(int)`.
        let open = p.pos() + 1;
        return template
            && p.nth_at(1, L_PAREN)
            && p.closer(open).is_some_and(|closer| !holds_expression(p, open, closer));
    }
    if TYPE_START.contains(first) && first != DECLTYPE_KW {
        return true;
    }
    if !template {
        if first != IDENT {
            return false;
        }
        let mut at = p.pos() + 1;
        if p.kind_at(at) != STAR {
            return false;
        }
        while p.kind_at(at) == STAR || QUALIFIERS.contains(p.kind_at(at)) {
            at += 1;
        }
        return matches!(p.kind_at(at), COMMA | R_PAREN);
    }
    if first == DECLTYPE_KW {
        return true;
    }
    if !matches!(first, IDENT | COLON2) {
        return false;
    }
    let Some(scan) = names::scan_name(p, p.pos(), Ctx::Expr) else { return false };
    let single = !scan.qualified && !scan.template;
    let known_type = is_type_name(p, scan.last) || scan.template;
    let after = p.kind_at(scan.end);
    match after {
        COMMA | GT | DOT3 => {
            if known_type {
                return true;
            }
            !(is_value(p, scan.last)
                || looks_like_constant(p, scan.last)
                || single && is_lowercase(p, scan.last))
        }
        STAR | AMP | AMP2 => {
            let mut at = scan.end;
            while matches!(p.kind_at(at), STAR | AMP | AMP2) || QUALIFIERS.contains(p.kind_at(at)) {
                at += 1;
            }
            // A function type that returns a pointer, as in `function_ref<T *(int)>`.
            matches!(p.kind_at(at), COMMA | GT | DOT3 | R_PAREN)
                || p.kind_at(at) == L_BRACK && p.kind_at(at + 1) == R_BRACK
                || p.kind_at(at) == L_PAREN
                    && p.closer(at).is_some_and(|closer| matches!(p.kind_at(closer + 1), COMMA | GT | DOT3))
        }
        L_PAREN => {
            known_type
                || p.kind_at(scan.end + 1) == R_PAREN
                || SPECIFIER_START.contains(p.kind_at(scan.end + 1))
                || p.kind_at(scan.end + 1) == STAR
        }
        L_BRACK => p.kind_at(scan.end + 1) == R_BRACK || known_type,
        COLON2 => p.kind_at(scan.end + 1) == STAR,
        _ => QUALIFIERS.contains(after),
    }
}

/// Whether a name is written in lower case, as variables and functions are in most styles,
/// with `std` types such as `string` known separately.
fn is_lowercase(p: &P<'_, '_>, index: usize) -> bool {
    let name = p.text_at(index);
    name.first().is_some_and(u8::is_ascii_lowercase)
        && !name.ends_with(b"_type")
        && !name.ends_with(b"_t")
        && !p.types.contains(name)
}

/// Tokens that cannot start an expression, at the start of a macro argument.
const NOT_AN_OPERAND: TokenSet = TokenSet::new(&[
    COMMA,
    DOT3,
    R_PAREN,
    SLASH,
    PERCENT,
    LT2,
    LT,
    GT,
    LT_EQ,
    GT_EQ,
    EQ2,
    NEQ,
    CARET,
    PIPE,
    PIPE2,
    QUESTION,
    COLON,
    EQ,
    STAR_EQ,
    SLASH_EQ,
    PERCENT_EQ,
    PLUS_EQ,
    MINUS_EQ,
    LT2_EQ,
    AMP_EQ,
    CARET_EQ,
    PIPE_EQ,
    DOT,
    ARROW,
    R_BRACK,
    R_BRACE,
    SEMICOLON,
    HASH,
    HASH2,
    RETURN_KW,
    IF_KW,
    ELSE_KW,
    WHILE_KW,
    FOR_KW,
    DO_KW,
    SWITCH_KW,
    CASE_KW,
    DEFAULT_KW,
    BREAK_KW,
    CONTINUE_KW,
    GOTO_KW,
    TYPEDEF_KW,
    EXTERN_KW,
    STATIC_KW,
    REGISTER_KW,
    INLINE_KW,
    PUBLIC_KW,
    PRIVATE_KW,
    PROTECTED_KW,
    NAMESPACE_KW,
    USING_KW,
    FRIEND_KW,
    VIRTUAL_KW,
]);

/// Tokens that cannot end an expression.
const NOT_AN_END: TokenSet = TokenSet::new(&[
    SLASH, PERCENT, LT2, LT, LT_EQ, GT_EQ, EQ2, NEQ, CARET, PIPE, PIPE2, AMP2, QUESTION, COLON, EQ, STAR_EQ,
    SLASH_EQ, PERCENT_EQ, PLUS_EQ, MINUS_EQ, LT2_EQ, AMP_EQ, CARET_EQ, PIPE_EQ, DOT, ARROW, PLUS, MINUS,
    STAR, AMP, TILDE, BANG, COMMA, COLON2,
]);

/// What the argument of a macro call that starts at the current token can be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Argument {
    /// Not an expression nor a type: it is empty, starts with what cannot start an
    /// expression, or holds a `;` or a keyword of a statement outside brackets.
    Raw,
    /// Not an expression: it ends with what cannot end one, or has two operands in a row.
    NotAnExpression,
    /// An expression or a type, as far as can be seen.
    Plain,
}

/// The shape of the argument of a macro call that starts at the current token.
pub(super) fn argument_ahead(p: &P<'_, '_>) -> Argument {
    const OPERAND_END: TokenSet = TokenSet::new(&[IDENT, INT_LITERAL, FLOAT_LITERAL, CHAR_LITERAL, R_BRACK]);
    const OPERAND_WORD: TokenSet = TokenSet::new(&[IDENT, INT_LITERAL, FLOAT_LITERAL, CHAR_LITERAL]);
    let mut at = p.pos();
    let first = p.kind_at(at);
    if NOT_AN_OPERAND.contains(first) {
        return Argument::Raw;
    }
    // A keyword alone, as in `FUNCTION(typeof, 1)`, other than a type or a literal.
    if KEYWORDS.contains(first)
        && !TYPE_KEYWORDS.contains(first)
        && !QUALIFIERS.contains(first)
        && !LITERALS.contains(first)
        && first != THIS_KW
        && matches!(p.kind_at(at + 1), COMMA | R_PAREN)
    {
        return Argument::Raw;
    }
    let typed = TYPE_START.contains(first);
    let mut last = SyntaxKind::EOF;
    let mut adjacent = false;
    loop {
        let mut kind = p.kind_at(at);
        match kind {
            COMMA | R_PAREN => break,
            L_BRACE if p.braces_hold_statements(at) => return Argument::Raw,
            L_PAREN | L_BRACK | L_BRACE => match p.closer(at) {
                Some(closer) => {
                    at = closer;
                    kind = p.kind_at(closer);
                }
                None => return Argument::Plain,
            },
            SEMICOLON | R_BRACE | R_BRACK | HASH | HASH2 | TRY_KW | RETURN_KW | IF_KW | ELSE_KW
            | WHILE_KW | FOR_KW | DO_KW | SWITCH_KW | CASE_KW | BREAK_KW | CONTINUE_KW | GOTO_KW
            | TYPEDEF_KW => {
                return Argument::Raw;
            }
            _ if kind == SyntaxKind::EOF => return Argument::Plain,
            // A type does not assign, as in `TESTONLY(int x = )`.
            EQ if typed => return Argument::Raw,
            _ if OPERAND_END.contains(last) && OPERAND_WORD.contains(kind) => adjacent = true,
            _ => {}
        }
        last = kind;
        at += 1;
    }
    if adjacent || NOT_AN_END.contains(last) { Argument::NotAnExpression } else { Argument::Plain }
}

/// Whether a parameter declaration could start at the current token: up to the next `,`
/// or `)`, there are only names, keywords, stars, references, `::`, angle brackets and
/// brackets, and the first is a name, a specifier, an attribute or `...`.
pub(super) fn param_ahead(p: &P<'_, '_>) -> bool {
    let mut at = p.pos();
    let first = p.kind_at(at);
    let second = p.kind_at(at + 1);
    let starts = match first {
        IDENT => {
            matches!(second, IDENT | STAR | COMMA | R_PAREN | AMP | AMP2 | COLON2 | LT)
                || second == L_PAREN && p.kind_at(at + 2) == STAR
        }
        COLON2 => true,
        L_BRACK => second == L_BRACK,
        // A keyword alone is a macro argument, as in `TEST(ostream_test, enum)`.
        _ if KEYWORDS.contains(first) && matches!(second, COMMA | R_PAREN) => TYPE_KEYWORDS.contains(first),
        _ => first == DOT3 || SPECIFIER_START.contains(first),
    };
    if !starts {
        return false;
    }
    loop {
        match p.kind_at(at) {
            COMMA | R_PAREN => return true,
            L_PAREN | L_BRACK => match p.closer(at) {
                Some(closer) => at = closer,
                None => return false,
            },
            IDENT | STAR | DOT3 | AMP | AMP2 | COLON2 | LT | GT => {}
            kind if KEYWORDS.contains(kind) => {}
            _ => return false,
        }
        at += 1;
    }
}

/// Whether the argument at the current token, which starts with a type keyword, ends with
/// a declared name, as in the macro argument `struct node *this`.
pub(super) fn declaration_argument(p: &P<'_, '_>) -> bool {
    let start = p.pos();
    let mut at = start;
    loop {
        let kind = p.kind_at(at);
        match kind {
            COMMA | R_PAREN | L_PAREN | L_BRACK => return false,
            _ if kind == SyntaxKind::EOF => return false,
            _ => {}
        }
        at += 1;
        if matches!(p.kind_at(at), COMMA | R_PAREN) {
            let before = p.kind_at(at - 2);
            return kind == IDENT
                && at - start >= 2
                && (before == STAR || before == IDENT || TYPE_KEYWORDS.contains(before));
        }
    }
}

/// Whether a range `for` loop, rather than a classic one, starts at the `(` at `open`:
/// a `:` at the top level, not part of `?:` and not after a second `;`.
pub(super) fn range_for_ahead(p: &P<'_, '_>, open: usize) -> bool {
    let Some(closer) = p.closer(open) else { return false };
    let mut at = open + 1;
    let (mut semicolons, mut questions) = (0, 0);
    while at < closer {
        match p.kind_at(at) {
            L_PAREN | L_BRACK | L_BRACE => at = p.closer(at).unwrap_or(closer),
            SEMICOLON => semicolons += 1,
            QUESTION => questions += 1,
            COLON if questions > 0 => questions -= 1,
            COLON => return semicolons <= 1,
            _ => {}
        }
        at += 1;
    }
    false
}

/// Whether the parenthesized condition of `if` or `switch` at `open` starts with an init
/// statement: a `;` at its top level.
pub(super) fn init_statement_ahead(p: &P<'_, '_>, open: usize) -> bool {
    let Some(closer) = p.closer(open) else { return false };
    let mut at = open + 1;
    while at < closer {
        match p.kind_at(at) {
            L_PAREN | L_BRACK | L_BRACE => at = p.closer(at).unwrap_or(closer),
            SEMICOLON => return true,
            _ => {}
        }
        at += 1;
    }
    false
}
