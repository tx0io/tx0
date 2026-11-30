//! Token, trivia and node kinds of C.
//!
//! Some conventions hold throughout:
//!
//! - Keywords have kinds of their own. Spellings that mean the same, such as `inline`,
//!   `__inline` and `__inline__`, or `_Bool` and `bool`, share a kind, and the text of
//!   such keywords is part of the fingerprint, so that changing the spelling still
//!   counts as a change. [`KEYWORDS`] lists them all.
//! - A preprocessor directive is a node whose tokens run from its `#` to the end of its
//!   line, line continuations included. Directives stand wherever they occur: between
//!   declarations, between statements, in the middle of an expression. A directive sits
//!   in the innermost node that is open when the next token after it is parsed, so it
//!   never starts or ends a node other than itself.
//! - Macros are not expanded. A macro use looks like a call or a name, and the parser
//!   reads the common shapes that are not plain C as what they most likely are: a name
//!   among the specifiers of a declaration that cannot be its declarator is a
//!   `TYPEDEF_NAME` or a `MACRO_SPECIFIER`, a call followed by a statement is a
//!   `MACRO_STMT` (as in `list_for_each(p, head) { ... }`), a call that stands alone at the
//!   top level is a `MACRO_INVOCATION`, and arguments of calls that are neither
//!   expressions nor types are `MACRO_ARG`s. The parser's module documentation lists the
//!   rules.
//! - Text in branches of conditional directives that the parser does not read is one
//!   piece of `INACTIVE` trivia per branch. Like a comment, it is not part of the syntax
//!   fingerprint; an edit in it changes the fingerprint only if it changes which branches
//!   are read, and with them the tokens. The lexer's module documentation says which
//!   branches are read.
//! - Declared names are `NAME` nodes; names used in expressions are `NAME_REF` nodes.
//!   Member names after `.` and `->`, labels after `goto` and the tags of structs, unions
//!   and enums are `NAME` nodes as well.
//! - Labels do not contain the statement after them: a `LABELED_STMT` holds a run of
//!   labels and then the statement, if there is one, so that a long run of `case` labels
//!   does not nest.
//!
//! Node shapes, informally:
//!
//! ```text
//! TRANSLATION_UNIT = (Directive | FUNCTION_DEF | DECLARATION | STATIC_ASSERT | ASM_STMT | MACRO_INVOCATION | ';')*
//!
//! INCLUDE_DIRECTIVE = '#' IDENT (HEADER_NAME | STRING_LITERAL | DIRECTIVE_TOKENS), for include, include_next and import
//! EMBED_DIRECTIVE  = '#' IDENT (HEADER_NAME | STRING_LITERAL | DIRECTIVE_TOKENS) DIRECTIVE_TOKENS?
//! DEFINE_DIRECTIVE = '#' IDENT NAME MACRO_PARAMS? MACRO_BODY?
//! MACRO_PARAMS     = '(' (IDENT | '...') (',' (IDENT | '...'))* ')', written right after the name
//! MACRO_BODY       = any tokens up to the end of the line
//! UNDEF_DIRECTIVE  = '#' IDENT NAME DIRECTIVE_TOKENS?
//! IF_DIRECTIVE     = '#' 'if' DIRECTIVE_TOKENS?, and ELIF_DIRECTIVE alike
//! IFDEF_DIRECTIVE  = '#' IDENT NAME? DIRECTIVE_TOKENS?, and IFNDEF, ELIFDEF and ELIFNDEF alike
//! ELSE_DIRECTIVE   = '#' 'else' DIRECTIVE_TOKENS?, and ENDIF_DIRECTIVE alike
//! LINE_DIRECTIVE   = '#' IDENT? DIRECTIVE_TOKENS, also the line markers `# 12 "file"`
//! ERROR_DIRECTIVE  = '#' IDENT DIRECTIVE_TOKENS?, and WARNING_DIRECTIVE alike
//! PRAGMA_DIRECTIVE = '#' IDENT DIRECTIVE_TOKENS?
//! NULL_DIRECTIVE   = '#'
//! OTHER_DIRECTIVE  = '#' any tokens, for unknown directives such as `#ident`
//!
//! FUNCTION_DEF     = SPECIFIERS? Declarator (ATTRIBUTE_SPEC | MACRO_SPECIFIER)* DECLARATION* COMPOUND_STMT, with K&R parameter declarations
//! DECLARATION      = SPECIFIERS (INIT_DECLARATOR (',' INIT_DECLARATOR)*)? ';'
//! INIT_DECLARATOR  = Declarator (ASM_LABEL | ATTRIBUTE_SPEC | MACRO_SPECIFIER)* ('=' Initializer)?
//! SPECIFIERS       = (Keyword | TYPEDEF_NAME | MACRO_SPECIFIER | STRUCT_SPEC | UNION_SPEC | ENUM_SPEC
//!                     | TYPEOF_SPEC | ATOMIC_SPEC | BITINT_SPEC | ALIGNAS_SPEC | ATTRIBUTE_SPEC)+
//! TYPEDEF_NAME     = IDENT, a name used as a type
//! MACRO_SPECIFIER  = IDENT TOKEN_TREE?, a macro among specifiers or after a declarator, such as `__init` or `__printf(1, 2)`
//! STRUCT_SPEC      = 'struct' ATTRIBUTE_SPEC* NAME? FIELD_LIST?, and UNION_SPEC alike
//! FIELD_LIST       = '{' (FIELD_DECL | STATIC_ASSERT | MACRO_INVOCATION | ';')* '}'
//! FIELD_DECL       = SPECIFIERS (FIELD_DECLARATOR (',' FIELD_DECLARATOR)*)? ';'
//! FIELD_DECLARATOR = Declarator? (':' Expr)? (ATTRIBUTE_SPEC | MACRO_SPECIFIER)*
//! ENUM_SPEC        = 'enum' ATTRIBUTE_SPEC* NAME? (':' TYPE_NAME)? ENUMERATOR_LIST?
//! ENUMERATOR_LIST  = '{' (ENUMERATOR (',' ENUMERATOR)* ','?)? '}'
//! ENUMERATOR       = NAME TOKEN_TREE? ATTRIBUTE_SPEC* ('=' Expr)?, with a TOKEN_TREE for a macro that makes enumerators
//! TYPEOF_SPEC      = ('typeof' | 'typeof_unqual') '(' (TYPE_NAME | Expr) ')'
//! ATOMIC_SPEC      = '_Atomic' '(' TYPE_NAME ')'
//! BITINT_SPEC      = '_BitInt' '(' Expr ')'
//! ALIGNAS_SPEC     = 'alignas' '(' (TYPE_NAME | Expr) ')'
//! ATTRIBUTE_SPEC   = '__attribute__' '(' '(' (ATTRIBUTE (',' ATTRIBUTE)*)? ')' ')' | '[' '[' (ATTRIBUTE (',' ATTRIBUTE)*)? ']' ']'
//!                  | '__declspec' TOKEN_TREE
//! ATTRIBUTE        = (IDENT | Keyword) (':' ':' IDENT)? TOKEN_TREE?
//! ASM_LABEL        = 'asm' '(' Expr ')'
//! TOKEN_TREE       = '(' any balanced tokens ')'
//!
//! Declarator       = NAME | POINTER_DECLARATOR | PAREN_DECLARATOR | ARRAY_DECLARATOR | FUNCTION_DECLARATOR,
//!                    without the NAME in abstract declarators, after (ATTRIBUTE_SPEC | MACRO_SPECIFIER)*
//! NAME             = IDENT TOKEN_TREE?, with a TOKEN_TREE for a name made by a macro, as in `FN(name)(int a)`
//! POINTER_DECLARATOR = '*' (Qualifier | ATTRIBUTE_SPEC | MACRO_SPECIFIER)* Declarator?
//! PAREN_DECLARATOR = '(' ATTRIBUTE_SPEC* Declarator ')'
//! ARRAY_DECLARATOR = Declarator? '[' ('static' | Qualifier | MACRO_SPECIFIER)* (Expr | '*')? ']'
//! FUNCTION_DECLARATOR = Declarator? PARAM_LIST
//! PARAM_LIST       = '(' ((PARAM | MACRO_ARG) (',' (PARAM | MACRO_ARG))* (',' '...')? | '...')? ')'
//! PARAM            = SPECIFIERS Declarator? (ATTRIBUTE_SPEC | MACRO_SPECIFIER)* | NAME | MACRO_SPECIFIER,
//!                    with a bare NAME in the identifier list of a K&R definition
//! TYPE_NAME        = SPECIFIERS Declarator?, abstract
//!
//! Initializer      = Expr | INITIALIZER_LIST
//! INITIALIZER_LIST = '{' (InitItem (',' InitItem)* ','?)? '}'
//! InitItem         = Initializer | DESIGNATED_INIT
//! DESIGNATED_INIT  = (FIELD_DESIGNATOR | ARRAY_DESIGNATOR)+ '='? Initializer | NAME ':' Initializer
//! FIELD_DESIGNATOR = '.' NAME
//! ARRAY_DESIGNATOR = '[' Expr ('...' Expr)? ']'
//! STATIC_ASSERT    = 'static_assert' '(' Expr (',' Expr)? ')' ';'
//! MACRO_INVOCATION = IDENT TOKEN_TREE? ';'?, a macro used where a declaration stands, or one that opens an
//!                    initializer: IDENT TOKEN_TREE (InitItem ','?)* IDENT ';'?
//!
//! COMPOUND_STMT    = '{' (Stmt | DECLARATION | FUNCTION_DEF | STATIC_ASSERT | LOCAL_LABEL_DECL)* '}'
//! LABELED_STMT     = (LABEL | CASE_LABEL | DEFAULT_LABEL)+ (Stmt | DECLARATION)?
//! LABEL            = NAME ':' ATTRIBUTE_SPEC*
//! CASE_LABEL       = 'case' Expr ('...' Expr)? ':'
//! DEFAULT_LABEL    = 'default' ':'
//! EXPR_STMT        = Expr ';'
//! IF_STMT          = 'if' ('(' Expr ')' | CALL_EXPR) Stmt ('else' Stmt)?, with a call for `if likely(x)`
//! SWITCH_STMT      = 'switch' '(' Expr ')' Stmt, and WHILE_STMT alike
//! DO_STMT          = 'do' Stmt ('while' '(' Expr ')' | CALL_EXPR) ';'
//! FOR_STMT         = 'for' '(' (DECLARATION | Expr? ';') Expr? ';' Expr? ')' Stmt
//! GOTO_STMT        = 'goto' (NAME | '*' Expr) ';'
//! CONTINUE_STMT    = 'continue' ';', and BREAK_STMT alike
//! RETURN_STMT      = 'return' Expr? ';'
//! EMPTY_STMT       = ';'
//! ASM_STMT         = 'asm' Qualifier* '(' Expr (ASM_SECTION)* ')' ';'
//! ASM_SECTION      = ':' (ASM_OPERAND (',' ASM_OPERAND)*)?
//! ASM_OPERAND      = ('[' IDENT ']')? Expr ('(' Expr ')')?, or a label name in the last section
//! LOCAL_LABEL_DECL = '__label__' NAME (',' NAME)* ';'
//! MACRO_STMT       = (CALL_EXPR | NAME_REF) Stmt?, a macro that takes a statement, or one without a `;`
//!
//! NAME_REF         = IDENT
//! LITERAL          = INT_LITERAL | FLOAT_LITERAL | CHAR_LITERAL | STRING_LITERAL | 'true' | 'false' | 'nullptr'
//! STRING_CONCAT    = (STRING_LITERAL | IDENT)+, adjacent strings, and macros between them as in `"%" PRIu64`
//! PAREN_EXPR       = '(' Expr ')'
//! STMT_EXPR        = '(' COMPOUND_STMT ')'
//! CALL_EXPR        = Expr ARG_LIST
//! ARG_LIST         = '(' ((Expr | TYPE_NAME | MACRO_ARG) (',' (Expr | TYPE_NAME | MACRO_ARG))*)? ')'
//! MACRO_ARG        = tokens that are neither an expression nor a type, possibly none
//! INDEX_EXPR       = Expr '[' Expr ']'
//! FIELD_EXPR       = Expr ('.' | '->') NAME
//! POSTFIX_EXPR     = Expr ('++' | '--')
//! PREFIX_EXPR      = ('++' | '--' | '&' | '*' | '+' | '-' | '~' | '!' | '&&' | '__extension__' | '__real__' | '__imag__') Expr
//! SIZEOF_EXPR      = 'sizeof' (Expr | '(' TYPE_NAME ')'), and ALIGNOF_EXPR alike
//! CAST_EXPR        = '(' TYPE_NAME ')' Expr
//! COMPOUND_LITERAL = '(' TYPE_NAME ')' INITIALIZER_LIST
//! BINARY_EXPR      = Expr Operator Expr, the comma operator included
//! ASSIGN_EXPR      = Expr AssignOperator Expr
//! CONDITIONAL_EXPR = Expr '?' Expr? ':' Expr, without the middle operand in GNU C
//! GENERIC_SELECTION = '_Generic' '(' Expr ',' GENERIC_ASSOC (',' GENERIC_ASSOC)* ')'
//! GENERIC_ASSOC    = (TYPE_NAME | 'default') ':' Expr
//! BUILTIN_EXPR     = BuiltinKeyword '(' (Expr | TYPE_NAME | Designators) (',' ...)* ')', for the builtins that take types
//! ```

use tx0_syntax::{SyntaxKind, TokenSet};

tx0_syntax::kinds! {
    names: KIND_NAMES, descriptions: KIND_DESCRIPTIONS;

    WHITESPACE: "whitespace",
    LINE_COMMENT: "comment",
    BLOCK_COMMENT: "comment",
    LINE_CONTINUATION: "line continuation",
    INACTIVE: "inactive text",

    IDENT: "identifier",
    INT_LITERAL: "integer literal",
    FLOAT_LITERAL: "floating literal",
    CHAR_LITERAL: "character literal",
    STRING_LITERAL: "string literal",
    HEADER_NAME: "header name",

    AUTO_KW: "`auto`",
    BREAK_KW: "`break`",
    CASE_KW: "`case`",
    CHAR_KW: "`char`",
    CONST_KW: "`const`",
    CONTINUE_KW: "`continue`",
    DEFAULT_KW: "`default`",
    DO_KW: "`do`",
    DOUBLE_KW: "`double`",
    ELSE_KW: "`else`",
    ENUM_KW: "`enum`",
    EXTERN_KW: "`extern`",
    FLOAT_KW: "`float`",
    FOR_KW: "`for`",
    GOTO_KW: "`goto`",
    IF_KW: "`if`",
    INLINE_KW: "`inline`",
    INT_KW: "`int`",
    LONG_KW: "`long`",
    REGISTER_KW: "`register`",
    RESTRICT_KW: "`restrict`",
    RETURN_KW: "`return`",
    SHORT_KW: "`short`",
    SIGNED_KW: "`signed`",
    SIZEOF_KW: "`sizeof`",
    STATIC_KW: "`static`",
    STRUCT_KW: "`struct`",
    SWITCH_KW: "`switch`",
    TYPEDEF_KW: "`typedef`",
    UNION_KW: "`union`",
    UNSIGNED_KW: "`unsigned`",
    VOID_KW: "`void`",
    VOLATILE_KW: "`volatile`",
    WHILE_KW: "`while`",
    ALIGNAS_KW: "`alignas`",
    ALIGNOF_KW: "`alignof`",
    BOOL_KW: "`bool`",
    CONSTEXPR_KW: "`constexpr`",
    FALSE_KW: "`false`",
    NULLPTR_KW: "`nullptr`",
    STATIC_ASSERT_KW: "`static_assert`",
    THREAD_LOCAL_KW: "`thread_local`",
    TRUE_KW: "`true`",
    TYPEOF_KW: "`typeof`",
    TYPEOF_UNQUAL_KW: "`typeof_unqual`",
    ATOMIC_KW: "`_Atomic`",
    BITINT_KW: "`_BitInt`",
    COMPLEX_KW: "`_Complex`",
    GENERIC_KW: "`_Generic`",
    IMAGINARY_KW: "`_Imaginary`",
    NORETURN_KW: "`_Noreturn`",
    EXTENDED_FLOAT_KW: "floating type",
    INT128_KW: "`__int128`",
    ASM_KW: "`asm`",
    ATTRIBUTE_KW: "`__attribute__`",
    AUTO_TYPE_KW: "`__auto_type`",
    DECLSPEC_KW: "`__declspec`",
    EXTENSION_KW: "`__extension__`",
    IMAG_KW: "`__imag__`",
    LABEL_KW: "`__label__`",
    REAL_KW: "`__real__`",
    BUILTIN_KW: "builtin",

    L_PAREN: "`(`",
    R_PAREN: "`)`",
    L_BRACE: "`{`",
    R_BRACE: "`}`",
    L_BRACK: "`[`",
    R_BRACK: "`]`",
    SEMICOLON: "`;`",
    COMMA: "`,`",
    DOT: "`.`",
    DOT3: "`...`",
    ARROW: "`->`",
    PLUS2: "`++`",
    MINUS2: "`--`",
    AMP: "`&`",
    STAR: "`*`",
    PLUS: "`+`",
    MINUS: "`-`",
    TILDE: "`~`",
    BANG: "`!`",
    SLASH: "`/`",
    PERCENT: "`%`",
    LT2: "`<<`",
    GT2: "`>>`",
    LT: "`<`",
    GT: "`>`",
    LT_EQ: "`<=`",
    GT_EQ: "`>=`",
    EQ2: "`==`",
    NEQ: "`!=`",
    CARET: "`^`",
    PIPE: "`|`",
    AMP2: "`&&`",
    PIPE2: "`||`",
    QUESTION: "`?`",
    COLON: "`:`",
    EQ: "`=`",
    STAR_EQ: "`*=`",
    SLASH_EQ: "`/=`",
    PERCENT_EQ: "`%=`",
    PLUS_EQ: "`+=`",
    MINUS_EQ: "`-=`",
    LT2_EQ: "`<<=`",
    GT2_EQ: "`>>=`",
    AMP_EQ: "`&=`",
    CARET_EQ: "`^=`",
    PIPE_EQ: "`|=`",
    HASH: "`#`",
    HASH2: "`##`",

    TRANSLATION_UNIT: "translation unit",

    INCLUDE_DIRECTIVE: "include directive",
    EMBED_DIRECTIVE: "embed directive",
    DEFINE_DIRECTIVE: "define directive",
    UNDEF_DIRECTIVE: "undef directive",
    IF_DIRECTIVE: "if directive",
    IFDEF_DIRECTIVE: "ifdef directive",
    IFNDEF_DIRECTIVE: "ifndef directive",
    ELIF_DIRECTIVE: "elif directive",
    ELIFDEF_DIRECTIVE: "elifdef directive",
    ELIFNDEF_DIRECTIVE: "elifndef directive",
    ELSE_DIRECTIVE: "else directive",
    ENDIF_DIRECTIVE: "endif directive",
    LINE_DIRECTIVE: "line directive",
    ERROR_DIRECTIVE: "error directive",
    WARNING_DIRECTIVE: "warning directive",
    PRAGMA_DIRECTIVE: "pragma directive",
    NULL_DIRECTIVE: "null directive",
    OTHER_DIRECTIVE: "directive",
    MACRO_PARAMS: "macro parameters",
    MACRO_BODY: "macro body",
    DIRECTIVE_TOKENS: "directive operands",

    FUNCTION_DEF: "function definition",
    DECLARATION: "declaration",
    INIT_DECLARATOR: "declarator",
    SPECIFIERS: "specifiers",
    TYPEDEF_NAME: "type name",
    MACRO_SPECIFIER: "macro",
    STRUCT_SPEC: "struct",
    UNION_SPEC: "union",
    FIELD_LIST: "fields",
    FIELD_DECL: "field declaration",
    FIELD_DECLARATOR: "field",
    ENUM_SPEC: "enum",
    ENUMERATOR_LIST: "enumerators",
    ENUMERATOR: "enumerator",
    TYPEOF_SPEC: "typeof",
    ATOMIC_SPEC: "atomic type",
    BITINT_SPEC: "bit-precise integer type",
    ALIGNAS_SPEC: "alignment specifier",
    ATTRIBUTE_SPEC: "attributes",
    ATTRIBUTE: "attribute",
    ASM_LABEL: "asm label",
    TOKEN_TREE: "token tree",
    NAME: "name",
    POINTER_DECLARATOR: "pointer declarator",
    PAREN_DECLARATOR: "parenthesized declarator",
    ARRAY_DECLARATOR: "array declarator",
    FUNCTION_DECLARATOR: "function declarator",
    PARAM_LIST: "parameters",
    PARAM: "parameter",
    TYPE_NAME: "type",
    INITIALIZER_LIST: "initializer list",
    DESIGNATED_INIT: "designated initializer",
    FIELD_DESIGNATOR: "field designator",
    ARRAY_DESIGNATOR: "array designator",
    STATIC_ASSERT: "static assertion",
    MACRO_INVOCATION: "macro invocation",

    COMPOUND_STMT: "block",
    LABELED_STMT: "labeled statement",
    LABEL: "label",
    CASE_LABEL: "case label",
    DEFAULT_LABEL: "default label",
    EXPR_STMT: "expression statement",
    IF_STMT: "if statement",
    SWITCH_STMT: "switch statement",
    WHILE_STMT: "while statement",
    DO_STMT: "do statement",
    FOR_STMT: "for statement",
    GOTO_STMT: "goto statement",
    CONTINUE_STMT: "continue statement",
    BREAK_STMT: "break statement",
    RETURN_STMT: "return statement",
    EMPTY_STMT: "empty statement",
    ASM_STMT: "asm statement",
    ASM_SECTION: "asm operands",
    ASM_OPERAND: "asm operand",
    LOCAL_LABEL_DECL: "local label declaration",
    MACRO_STMT: "macro statement",

    NAME_REF: "name",
    LITERAL: "literal",
    STRING_CONCAT: "string concatenation",
    PAREN_EXPR: "parenthesized expression",
    STMT_EXPR: "statement expression",
    CALL_EXPR: "call",
    ARG_LIST: "arguments",
    MACRO_ARG: "macro argument",
    INDEX_EXPR: "subscript",
    FIELD_EXPR: "member access",
    POSTFIX_EXPR: "postfix expression",
    PREFIX_EXPR: "prefix expression",
    SIZEOF_EXPR: "sizeof expression",
    ALIGNOF_EXPR: "alignof expression",
    CAST_EXPR: "cast",
    COMPOUND_LITERAL: "compound literal",
    BINARY_EXPR: "binary expression",
    ASSIGN_EXPR: "assignment",
    CONDITIONAL_EXPR: "conditional expression",
    GENERIC_SELECTION: "generic selection",
    GENERIC_ASSOC: "generic association",
    BUILTIN_EXPR: "builtin call",
}

/// Keywords with several spellings, whose text tells them apart.
const SPELLED_KEYWORDS: TokenSet = TokenSet::new(&[
    CONST_KW,
    INLINE_KW,
    RESTRICT_KW,
    SIGNED_KW,
    VOLATILE_KW,
    ALIGNAS_KW,
    ALIGNOF_KW,
    BOOL_KW,
    STATIC_ASSERT_KW,
    THREAD_LOCAL_KW,
    TYPEOF_KW,
    TYPEOF_UNQUAL_KW,
    COMPLEX_KW,
    EXTENDED_FLOAT_KW,
    INT128_KW,
    ASM_KW,
    ATTRIBUTE_KW,
    IMAG_KW,
    REAL_KW,
    BUILTIN_KW,
]);

/// Tokens whose text is part of the syntax fingerprint.
pub(crate) const TEXT_KINDS: TokenSet = SPELLED_KEYWORDS.union(TokenSet::new(&[
    IDENT,
    INT_LITERAL,
    FLOAT_LITERAL,
    CHAR_LITERAL,
    STRING_LITERAL,
    HEADER_NAME,
    SyntaxKind::UNKNOWN,
]));

/// Every keyword.
pub const KEYWORDS: TokenSet = TokenSet::new(&[
    AUTO_KW,
    BREAK_KW,
    CASE_KW,
    CHAR_KW,
    CONST_KW,
    CONTINUE_KW,
    DEFAULT_KW,
    DO_KW,
    DOUBLE_KW,
    ELSE_KW,
    ENUM_KW,
    EXTERN_KW,
    FLOAT_KW,
    FOR_KW,
    GOTO_KW,
    IF_KW,
    INLINE_KW,
    INT_KW,
    LONG_KW,
    REGISTER_KW,
    RESTRICT_KW,
    RETURN_KW,
    SHORT_KW,
    SIGNED_KW,
    SIZEOF_KW,
    STATIC_KW,
    STRUCT_KW,
    SWITCH_KW,
    TYPEDEF_KW,
    UNION_KW,
    UNSIGNED_KW,
    VOID_KW,
    VOLATILE_KW,
    WHILE_KW,
    ALIGNAS_KW,
    ALIGNOF_KW,
    BOOL_KW,
    CONSTEXPR_KW,
    FALSE_KW,
    NULLPTR_KW,
    STATIC_ASSERT_KW,
    THREAD_LOCAL_KW,
    TRUE_KW,
    TYPEOF_KW,
    TYPEOF_UNQUAL_KW,
    ATOMIC_KW,
    BITINT_KW,
    COMPLEX_KW,
    GENERIC_KW,
    IMAGINARY_KW,
    NORETURN_KW,
    EXTENDED_FLOAT_KW,
    INT128_KW,
    ASM_KW,
    ATTRIBUTE_KW,
    AUTO_TYPE_KW,
    DECLSPEC_KW,
    EXTENSION_KW,
    IMAG_KW,
    LABEL_KW,
    REAL_KW,
    BUILTIN_KW,
]);

/// Keywords that name a type, or a part of one, by themselves.
pub const TYPE_KEYWORDS: TokenSet = TokenSet::new(&[
    CHAR_KW,
    DOUBLE_KW,
    FLOAT_KW,
    INT_KW,
    LONG_KW,
    SHORT_KW,
    SIGNED_KW,
    UNSIGNED_KW,
    VOID_KW,
    BOOL_KW,
    COMPLEX_KW,
    IMAGINARY_KW,
    EXTENDED_FLOAT_KW,
    INT128_KW,
    AUTO_TYPE_KW,
]);

/// Type qualifiers.
pub const QUALIFIERS: TokenSet = TokenSet::new(&[CONST_KW, VOLATILE_KW, RESTRICT_KW, ATOMIC_KW]);

/// Storage classes and function specifiers.
pub const STORAGE: TokenSet = TokenSet::new(&[
    AUTO_KW,
    EXTERN_KW,
    REGISTER_KW,
    STATIC_KW,
    TYPEDEF_KW,
    THREAD_LOCAL_KW,
    CONSTEXPR_KW,
    INLINE_KW,
    NORETURN_KW,
    EXTENSION_KW,
]);

/// Literal tokens, the keywords `true`, `false` and `nullptr` included.
pub const LITERALS: TokenSet =
    TokenSet::new(&[INT_LITERAL, FLOAT_LITERAL, CHAR_LITERAL, STRING_LITERAL, TRUE_KW, FALSE_KW, NULLPTR_KW]);

/// The keyword spelled `word`, if any.
#[allow(clippy::too_many_lines, reason = "a table of keywords, which reads best in one piece")]
pub(crate) fn keyword(word: &[u8]) -> Option<SyntaxKind> {
    // Keywords are lowercase or start with an underscore, and are 2 to 30 bytes long; the
    // others are compared with the few keywords of their first letter.
    let first = *word.first()?;
    if !(first.is_ascii_lowercase() || first == b'_') || !(2..=30).contains(&word.len()) {
        return None;
    }
    let kind = match first {
        b'_' => match word {
            b"__const" | b"__const__" => CONST_KW,
            b"__inline" | b"__inline__" => INLINE_KW,
            b"__restrict" | b"__restrict__" => RESTRICT_KW,
            b"__signed" | b"__signed__" => SIGNED_KW,
            b"__volatile" | b"__volatile__" => VOLATILE_KW,
            b"_Alignas" => ALIGNAS_KW,
            b"_Alignof" | b"__alignof" | b"__alignof__" => ALIGNOF_KW,
            b"_Bool" => BOOL_KW,
            b"_Static_assert" => STATIC_ASSERT_KW,
            b"_Thread_local" | b"__thread" => THREAD_LOCAL_KW,
            b"__typeof" | b"__typeof__" => TYPEOF_KW,
            b"__typeof_unqual" | b"__typeof_unqual__" => TYPEOF_UNQUAL_KW,
            b"_Atomic" => ATOMIC_KW,
            b"_BitInt" => BITINT_KW,
            b"_Complex" | b"__complex" | b"__complex__" => COMPLEX_KW,
            b"_Generic" => GENERIC_KW,
            b"_Imaginary" => IMAGINARY_KW,
            b"_Noreturn" => NORETURN_KW,
            b"_Float16" | b"_Float32" | b"_Float64" | b"_Float128" | b"_Float32x" | b"_Float64x"
            | b"_Float128x" | b"_Decimal32" | b"_Decimal64" | b"_Decimal128" | b"__float128"
            | b"__float80" | b"__ibm128" | b"__fp16" | b"__bf16" => EXTENDED_FLOAT_KW,
            b"__int128" | b"__int128__" => INT128_KW,
            b"__asm" | b"__asm__" => ASM_KW,
            b"__attribute" | b"__attribute__" => ATTRIBUTE_KW,
            b"__auto_type" => AUTO_TYPE_KW,
            b"__declspec" => DECLSPEC_KW,
            b"__extension__" => EXTENSION_KW,
            b"__imag" | b"__imag__" => IMAG_KW,
            b"__label__" => LABEL_KW,
            b"__real" | b"__real__" => REAL_KW,
            b"__builtin_offsetof"
            | b"__builtin_va_arg"
            | b"__builtin_types_compatible_p"
            | b"__builtin_convertvector"
            | b"__builtin_bit_cast" => BUILTIN_KW,
            _ => return None,
        },
        b'a' => match word {
            b"auto" => AUTO_KW,
            b"alignas" => ALIGNAS_KW,
            b"alignof" => ALIGNOF_KW,
            b"asm" => ASM_KW,
            _ => return None,
        },
        b'b' => match word {
            b"break" => BREAK_KW,
            b"bool" => BOOL_KW,
            _ => return None,
        },
        b'c' => match word {
            b"case" => CASE_KW,
            b"char" => CHAR_KW,
            b"const" => CONST_KW,
            b"continue" => CONTINUE_KW,
            b"constexpr" => CONSTEXPR_KW,
            _ => return None,
        },
        b'd' => match word {
            b"default" => DEFAULT_KW,
            b"do" => DO_KW,
            b"double" => DOUBLE_KW,
            _ => return None,
        },
        b'e' => match word {
            b"else" => ELSE_KW,
            b"enum" => ENUM_KW,
            b"extern" => EXTERN_KW,
            _ => return None,
        },
        b'f' => match word {
            b"float" => FLOAT_KW,
            b"for" => FOR_KW,
            b"false" => FALSE_KW,
            _ => return None,
        },
        b'g' => match word {
            b"goto" => GOTO_KW,
            _ => return None,
        },
        b'i' => match word {
            b"if" => IF_KW,
            b"inline" => INLINE_KW,
            b"int" => INT_KW,
            _ => return None,
        },
        b'l' => match word {
            b"long" => LONG_KW,
            _ => return None,
        },
        b'n' => match word {
            b"nullptr" => NULLPTR_KW,
            _ => return None,
        },
        b'r' => match word {
            b"register" => REGISTER_KW,
            b"restrict" => RESTRICT_KW,
            b"return" => RETURN_KW,
            _ => return None,
        },
        b's' => match word {
            b"short" => SHORT_KW,
            b"signed" => SIGNED_KW,
            b"sizeof" => SIZEOF_KW,
            b"static" => STATIC_KW,
            b"struct" => STRUCT_KW,
            b"switch" => SWITCH_KW,
            b"static_assert" => STATIC_ASSERT_KW,
            _ => return None,
        },
        b't' => match word {
            b"typedef" => TYPEDEF_KW,
            b"thread_local" => THREAD_LOCAL_KW,
            b"true" => TRUE_KW,
            b"typeof" => TYPEOF_KW,
            b"typeof_unqual" => TYPEOF_UNQUAL_KW,
            _ => return None,
        },
        b'u' => match word {
            b"union" => UNION_KW,
            b"unsigned" => UNSIGNED_KW,
            _ => return None,
        },
        b'v' => match word {
            b"void" => VOID_KW,
            b"volatile" => VOLATILE_KW,
            _ => return None,
        },
        b'w' => match word {
            b"while" => WHILE_KW,
            _ => return None,
        },
        _ => return None,
    };
    Some(kind)
}
