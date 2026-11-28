//! Token, trivia and node kinds of C++.
//!
//! The conventions of C hold here as well (see `tx0_c::kind`): keywords have kinds of their
//! own, spellings that mean the same share one and keep their text in the fingerprint,
//! directives are nodes where they stand, macros are not expanded, and branches of
//! conditional directives that are not read are `INACTIVE` trivia. In addition:
//!
//! - `>` is always a token of its own. A shift `a >> b` is a `BINARY_EXPR` with two `GT`
//!   tokens that follow each other without space, and `a >>= b` an `ASSIGN_EXPR` with `GT`
//!   and `GT_EQ`, so that `vector<vector<int>>` closes two argument lists.
//! - The alternative tokens `and`, `or`, `not`, `bitand` and the others are lexed as the
//!   operators they stand for.
//! - Declared names are `NAME` nodes and names used in expressions `NAME_REF` nodes, as in
//!   C. A qualified name, such as `std::vector<int>::size_type` or `A::f`, is a
//!   `QUALIFIED_NAME` of segments joined by `::`; the last segment of a declared name is a
//!   `NAME`, `DESTRUCTOR_NAME`, `OPERATOR_NAME` or `CONVERSION_NAME`, the others are
//!   `NAME_REF`, `TEMPLATE_ID` or `DECLTYPE_SPEC`.
//! - A type named in specifiers is a `TYPEDEF_NAME`. It holds the identifier itself, or a
//!   `TEMPLATE_ID` or `QUALIFIED_NAME`, after `typename` if that is written.
//! - Classes, structs and unions are all `CLASS_SPEC`s; their keyword tells them apart.
//!   Their members are declarations like any other, with `ACCESS_SPEC` labels between them.
//! - `override`, `final`, `import` and `module` are identifiers where they are not used as
//!   such keywords and `IDENT` tokens in any case.
//!
//! Node shapes, informally, beyond those of C:
//!
//! ```text
//! TRANSLATION_UNIT = Item*
//! Item             = Directive | FUNCTION_DEF | DECLARATION | TEMPLATE_DECL | NAMESPACE_DEF | NAMESPACE_ALIAS
//!                  | LINKAGE_SPEC | USING_DIRECTIVE | USING_DECL | ALIAS_DECL | STATIC_ASSERT | CONCEPT_DEF
//!                  | EXPLICIT_INSTANTIATION | MODULE_DECL | IMPORT_DECL | EXPORT_DECL | ASM_STMT
//!                  | MACRO_INVOCATION | ';'
//!
//! NAMESPACE_DEF    = 'inline'? 'namespace' ATTRIBUTE_SPEC* (NAME | QUALIFIED_NAME)? DECLARATION_LIST
//! NAMESPACE_ALIAS  = 'namespace' NAME '=' (NAME_REF | QUALIFIED_NAME) ';'
//! DECLARATION_LIST = '{' Item* '}'
//! LINKAGE_SPEC     = 'extern' STRING_LITERAL (DECLARATION_LIST | Item)
//! USING_DIRECTIVE  = ATTRIBUTE_SPEC* 'using' 'namespace' (NAME_REF | QUALIFIED_NAME) ';'
//! USING_DECL       = 'using' ('typename' | 'enum')? Name '...'? (',' Name '...'?)* ';'
//! ALIAS_DECL       = 'using' NAME ATTRIBUTE_SPEC* '=' TYPE_NAME ';'
//! TEMPLATE_DECL    = 'template' TEMPLATE_PARAM_LIST REQUIRES_CLAUSE? Item
//! TEMPLATE_PARAM_LIST = '<' (TemplateParam (',' TemplateParam)*)? '>'
//! TemplateParam    = TYPE_PARAM | TEMPLATE_TEMPLATE_PARAM | PARAM
//! TYPE_PARAM       = ('typename' | 'class' | TYPEDEF_NAME) '...'? NAME? ('=' TYPE_NAME)?
//! TEMPLATE_TEMPLATE_PARAM = 'template' TEMPLATE_PARAM_LIST ('class' | 'typename') '...'? NAME? ('=' TYPE_NAME)?
//! EXPLICIT_INSTANTIATION = 'extern'? 'template' (DECLARATION | FUNCTION_DEF)
//! CONCEPT_DEF      = 'concept' NAME ATTRIBUTE_SPEC* '=' Expr ';'
//! REQUIRES_CLAUSE  = 'requires' Expr
//! MODULE_DECL      = 'export'? 'module' (ModuleName (':' ModuleName)? | ':' 'private')? ATTRIBUTE_SPEC* ';'
//! IMPORT_DECL      = 'export'? 'import' (ModuleName | ':' ModuleName | header tokens | STRING_LITERAL) ATTRIBUTE_SPEC* ';'
//! ModuleName       = IDENT ('.' IDENT)*
//! EXPORT_DECL      = 'export' (DECLARATION_LIST | Item)
//!
//! FUNCTION_DEF     = SPECIFIERS? Declarator (ATTRIBUTE_SPEC | MACRO_SPECIFIER)* (CTOR_INITIALIZER? COMPOUND_STMT | TRY_STMT | DEFAULT_BODY)
//! CTOR_INITIALIZER = ':' MEM_INITIALIZER (',' MEM_INITIALIZER)*
//! MEM_INITIALIZER  = (NAME_REF | TEMPLATE_ID | QUALIFIED_NAME) (ARG_LIST | INITIALIZER_LIST) '...'?
//! DEFAULT_BODY     = '=' ('default' | 'delete') ';'
//! DECLARATION      = ATTRIBUTE_SPEC* SPECIFIERS (INIT_DECLARATOR (',' INIT_DECLARATOR)*)? ';',
//!                    also without the `;` as the condition of `if`, `while` and `switch` and in a range `for`
//! INIT_DECLARATOR  = Declarator (ASM_LABEL | ATTRIBUTE_SPEC | MACRO_SPECIFIER)* (':' Expr)? ('=' Initializer | ARG_LIST | INITIALIZER_LIST)?
//! SPECIFIERS       = (Keyword | TYPEDEF_NAME | MACRO_SPECIFIER | CLASS_SPEC | ENUM_SPEC | DECLTYPE_SPEC
//!                     | TYPEOF_SPEC | ATOMIC_SPEC | ALIGNAS_SPEC | ATTRIBUTE_SPEC | EXPLICIT_SPEC)+
//! TYPEDEF_NAME     = 'typename'? (IDENT | TEMPLATE_ID | QUALIFIED_NAME) | NAME_REF 'auto', for a constrained `auto`
//! EXPLICIT_SPEC    = 'explicit' '(' Expr ')'
//! CLASS_SPEC       = ('class' | 'struct' | 'union') ATTRIBUTE_SPEC* (NAME | TEMPLATE_ID | QUALIFIED_NAME)? IDENT? BASE_CLAUSE? MEMBER_LIST?,
//!                    with `final` as the IDENT
//! BASE_CLAUSE      = ':' BASE_SPEC (',' BASE_SPEC)*
//! BASE_SPEC        = ATTRIBUTE_SPEC* ('virtual' | 'public' | 'protected' | 'private')* TYPEDEF_NAME '...'?
//! MEMBER_LIST      = '{' (Item | ACCESS_SPEC)* '}'
//! ACCESS_SPEC      = ('public' | 'protected' | 'private') ':'
//! ENUM_SPEC        = 'enum' ('class' | 'struct')? ATTRIBUTE_SPEC* (NAME | QUALIFIED_NAME)? (':' TYPE_NAME)? ENUMERATOR_LIST?
//! DECLTYPE_SPEC    = 'decltype' '(' (Expr | 'auto') ')'
//!
//! Declarator       = NAME | QUALIFIED_NAME | TEMPLATE_ID | DESTRUCTOR_NAME | OPERATOR_NAME | CONVERSION_NAME
//!                  | POINTER_DECLARATOR | REFERENCE_DECLARATOR | MEMBER_POINTER_DECLARATOR | PACK_DECLARATOR
//!                  | PAREN_DECLARATOR | ARRAY_DECLARATOR | FUNCTION_DECLARATOR | STRUCTURED_BINDING
//! REFERENCE_DECLARATOR = ('&' | '&&') ATTRIBUTE_SPEC* Declarator?
//! MEMBER_POINTER_DECLARATOR = '::'? (Segment '::')+ '*' Qualifier* Declarator?
//! PACK_DECLARATOR  = '...' Declarator?
//! STRUCTURED_BINDING = '[' NAME (',' NAME)* ']'
//! FUNCTION_DECLARATOR = Declarator? PARAM_LIST (Qualifier | '&' | '&&' | NOEXCEPT_SPEC | THROW_SPEC | ATTRIBUTE_SPEC
//!                    | TRAILING_RETURN | VIRT_SPECIFIER | REQUIRES_CLAUSE)*
//! PARAM            = ATTRIBUTE_SPEC* 'this'? SPECIFIERS Declarator? ('=' Initializer)?
//! TRAILING_RETURN  = '->' TYPE_NAME
//! NOEXCEPT_SPEC    = 'noexcept' ('(' Expr ')')?
//! THROW_SPEC       = 'throw' TOKEN_TREE
//! VIRT_SPECIFIER   = IDENT, `override` or `final`
//! DESTRUCTOR_NAME  = '~' (IDENT | DECLTYPE_SPEC)
//! OPERATOR_NAME    = 'operator' (Operator | '(' ')' | '[' ']' | ('new' | 'delete') ('[' ']')? | STRING_LITERAL IDENT? | 'co_await')
//! CONVERSION_NAME  = 'operator' TYPE_NAME
//! QUALIFIED_NAME   = '::'? Segment ('::' 'template'? Segment)*
//! Segment          = NAME_REF | NAME | TEMPLATE_ID | DECLTYPE_SPEC | DESTRUCTOR_NAME | OPERATOR_NAME | CONVERSION_NAME
//! TEMPLATE_ID      = (NAME_REF | NAME | OPERATOR_NAME) TEMPLATE_ARGS
//! TEMPLATE_ARGS    = '<' ((TYPE_NAME | Expr) '...'? (',' (TYPE_NAME | Expr) '...'?)*)? '>'
//!
//! COMPOUND_STMT    = '{' (Stmt | Item)* '}'
//! IF_STMT          = 'if' ('constexpr' | '!'? 'consteval')? ('(' InitStmt? (Expr | DECLARATION) ')')? Stmt ('else' Stmt)?
//! SWITCH_STMT      = 'switch' '(' InitStmt? (Expr | DECLARATION) ')' Stmt, and WHILE_STMT alike, without InitStmt
//! InitStmt         = EXPR_STMT | DECLARATION | ALIAS_DECL | ';'
//! FOR_RANGE_STMT   = 'for' '(' InitStmt? DECLARATION ':' (Expr | INITIALIZER_LIST) ')' Stmt
//! TRY_STMT         = 'try' CTOR_INITIALIZER? COMPOUND_STMT CATCH_CLAUSE*
//! CATCH_CLAUSE     = 'catch' '(' (PARAM | '...') ')' COMPOUND_STMT
//! CO_RETURN_STMT   = 'co_return' (Expr | INITIALIZER_LIST)? ';'
//!
//! THIS_EXPR        = 'this'
//! LAMBDA_EXPR      = LAMBDA_CAPTURE TEMPLATE_PARAM_LIST? REQUIRES_CLAUSE? ATTRIBUTE_SPEC* PARAM_LIST?
//!                    (Keyword | ATTRIBUTE_SPEC | NOEXCEPT_SPEC | TRAILING_RETURN | REQUIRES_CLAUSE)* COMPOUND_STMT
//! LAMBDA_CAPTURE   = '[' (CAPTURE (',' CAPTURE)*)? ']'
//! CAPTURE          = '=' | '&' | '&'? '*'? 'this' | '&'? '...'? IDENT '...'? Initializer?
//! NEW_EXPR         = '::'? 'new' ARG_LIST? (TYPE_NAME | '(' TYPE_NAME ')') (ARG_LIST | INITIALIZER_LIST)?
//! DELETE_EXPR      = '::'? 'delete' ('[' ']')? Expr
//! THROW_EXPR       = 'throw' Expr?
//! CXX_CAST_EXPR    = CAST_KW '<' TYPE_NAME '>' '(' Expr ')'
//! TYPEID_EXPR      = 'typeid' '(' (TYPE_NAME | Expr) ')'
//! NOEXCEPT_EXPR    = 'noexcept' '(' Expr ')'
//! FUNCTIONAL_CAST  = TYPE_NAME (ARG_LIST | INITIALIZER_LIST) | (NAME_REF | TEMPLATE_ID | QUALIFIED_NAME) INITIALIZER_LIST
//! PACK_EXPANSION   = Expr '...'
//! FOLD_EXPR        = '(' (Expr Operator)? '...' (Operator Expr)? ')'
//! REQUIRES_EXPR    = 'requires' PARAM_LIST? REQUIREMENT_LIST
//! REQUIREMENT_LIST = '{' REQUIREMENT* '}'
//! REQUIREMENT      = Expr ';' | 'typename' TYPEDEF_NAME ';' | '{' Expr '}' 'noexcept'? ('->' TYPE_NAME)? ';' | REQUIRES_CLAUSE ';'
//! SIZEOF_EXPR      = 'sizeof' ('...' '(' IDENT ')' | Expr | '(' TYPE_NAME ')')
//! FIELD_EXPR       = Expr ('.' | '->') 'template'? (NAME | TEMPLATE_ID | QUALIFIED_NAME | DESTRUCTOR_NAME | OPERATOR_NAME)
//! BINARY_EXPR      = Expr Operator Expr, with '.*', '->*' and '<=>' among the operators
//! PREFIX_EXPR      = (... | 'co_await') Expr
//! CO_YIELD_EXPR    = 'co_yield' (Expr | INITIALIZER_LIST)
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
    RESTRICT_KW: "`__restrict`",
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
    TYPEOF_KW: "`__typeof__`",
    ATOMIC_KW: "`_Atomic`",
    COMPLEX_KW: "`_Complex`",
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

    CLASS_KW: "`class`",
    NAMESPACE_KW: "`namespace`",
    TEMPLATE_KW: "`template`",
    TYPENAME_KW: "`typename`",
    PUBLIC_KW: "`public`",
    PRIVATE_KW: "`private`",
    PROTECTED_KW: "`protected`",
    VIRTUAL_KW: "`virtual`",
    FRIEND_KW: "`friend`",
    OPERATOR_KW: "`operator`",
    NEW_KW: "`new`",
    DELETE_KW: "`delete`",
    THIS_KW: "`this`",
    THROW_KW: "`throw`",
    TRY_KW: "`try`",
    CATCH_KW: "`catch`",
    USING_KW: "`using`",
    EXPLICIT_KW: "`explicit`",
    MUTABLE_KW: "`mutable`",
    DECLTYPE_KW: "`decltype`",
    NOEXCEPT_KW: "`noexcept`",
    CONCEPT_KW: "`concept`",
    REQUIRES_KW: "`requires`",
    CO_AWAIT_KW: "`co_await`",
    CO_YIELD_KW: "`co_yield`",
    CO_RETURN_KW: "`co_return`",
    CONSTEVAL_KW: "`consteval`",
    CONSTINIT_KW: "`constinit`",
    EXPORT_KW: "`export`",
    CAST_KW: "cast keyword",
    TYPEID_KW: "`typeid`",
    CHAR_N_KW: "character type",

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
    AMP_EQ: "`&=`",
    CARET_EQ: "`^=`",
    PIPE_EQ: "`|=`",
    HASH: "`#`",
    HASH2: "`##`",
    COLON2: "`::`",
    DOT_STAR: "`.*`",
    ARROW_STAR: "`->*`",
    SPACESHIP: "`<=>`",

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
    CLASS_SPEC: "class",
    BASE_CLAUSE: "base classes",
    BASE_SPEC: "base class",
    MEMBER_LIST: "members",
    ACCESS_SPEC: "access specifier",
    ENUM_SPEC: "enum",
    ENUMERATOR_LIST: "enumerators",
    ENUMERATOR: "enumerator",
    DECLTYPE_SPEC: "decltype",
    TYPEOF_SPEC: "typeof",
    ATOMIC_SPEC: "atomic type",
    ALIGNAS_SPEC: "alignment specifier",
    EXPLICIT_SPEC: "explicit specifier",
    ATTRIBUTE_SPEC: "attributes",
    ATTRIBUTE: "attribute",
    ASM_LABEL: "asm label",
    TOKEN_TREE: "token tree",
    NAME: "name",
    QUALIFIED_NAME: "qualified name",
    TEMPLATE_ID: "template name",
    TEMPLATE_ARGS: "template arguments",
    DESTRUCTOR_NAME: "destructor name",
    OPERATOR_NAME: "operator name",
    CONVERSION_NAME: "conversion name",
    POINTER_DECLARATOR: "pointer declarator",
    REFERENCE_DECLARATOR: "reference declarator",
    MEMBER_POINTER_DECLARATOR: "member pointer declarator",
    PACK_DECLARATOR: "pack declarator",
    PAREN_DECLARATOR: "parenthesized declarator",
    ARRAY_DECLARATOR: "array declarator",
    FUNCTION_DECLARATOR: "function declarator",
    STRUCTURED_BINDING: "structured binding",
    PARAM_LIST: "parameters",
    PARAM: "parameter",
    TRAILING_RETURN: "trailing return type",
    NOEXCEPT_SPEC: "noexcept specifier",
    THROW_SPEC: "exception specification",
    VIRT_SPECIFIER: "virtual specifier",
    TYPE_NAME: "type",
    INITIALIZER_LIST: "initializer list",
    DESIGNATED_INIT: "designated initializer",
    FIELD_DESIGNATOR: "field designator",
    ARRAY_DESIGNATOR: "array designator",
    STATIC_ASSERT: "static assertion",
    MACRO_INVOCATION: "macro invocation",
    CTOR_INITIALIZER: "constructor initializers",
    MEM_INITIALIZER: "member initializer",
    DEFAULT_BODY: "defaulted or deleted body",
    NAMESPACE_DEF: "namespace",
    NAMESPACE_ALIAS: "namespace alias",
    DECLARATION_LIST: "declarations",
    LINKAGE_SPEC: "linkage specification",
    USING_DIRECTIVE: "using directive",
    USING_DECL: "using declaration",
    ALIAS_DECL: "alias declaration",
    TEMPLATE_DECL: "template",
    TEMPLATE_PARAM_LIST: "template parameters",
    TYPE_PARAM: "type parameter",
    TEMPLATE_TEMPLATE_PARAM: "template template parameter",
    EXPLICIT_INSTANTIATION: "explicit instantiation",
    CONCEPT_DEF: "concept",
    REQUIRES_CLAUSE: "requires clause",
    MODULE_DECL: "module declaration",
    IMPORT_DECL: "import declaration",
    EXPORT_DECL: "export declaration",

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
    FOR_RANGE_STMT: "range for statement",
    GOTO_STMT: "goto statement",
    CONTINUE_STMT: "continue statement",
    BREAK_STMT: "break statement",
    RETURN_STMT: "return statement",
    CO_RETURN_STMT: "co_return statement",
    EMPTY_STMT: "empty statement",
    TRY_STMT: "try statement",
    CATCH_CLAUSE: "catch clause",
    ASM_STMT: "asm statement",
    ASM_SECTION: "asm operands",
    ASM_OPERAND: "asm operand",
    LOCAL_LABEL_DECL: "local label declaration",
    MACRO_STMT: "macro statement",

    NAME_REF: "name",
    THIS_EXPR: "this",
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
    CXX_CAST_EXPR: "named cast",
    FUNCTIONAL_CAST: "functional cast",
    COMPOUND_LITERAL: "compound literal",
    BINARY_EXPR: "binary expression",
    ASSIGN_EXPR: "assignment",
    CONDITIONAL_EXPR: "conditional expression",
    BUILTIN_EXPR: "builtin call",
    LAMBDA_EXPR: "lambda",
    LAMBDA_CAPTURE: "captures",
    CAPTURE: "capture",
    NEW_EXPR: "new expression",
    DELETE_EXPR: "delete expression",
    THROW_EXPR: "throw expression",
    TYPEID_EXPR: "typeid expression",
    NOEXCEPT_EXPR: "noexcept expression",
    PACK_EXPANSION: "pack expansion",
    FOLD_EXPR: "fold expression",
    REQUIRES_EXPR: "requires expression",
    REQUIREMENT_LIST: "requirements",
    REQUIREMENT: "requirement",
    CO_YIELD_EXPR: "co_yield expression",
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
    COMPLEX_KW,
    EXTENDED_FLOAT_KW,
    INT128_KW,
    ASM_KW,
    ATTRIBUTE_KW,
    IMAG_KW,
    REAL_KW,
    BUILTIN_KW,
    DECLTYPE_KW,
    CAST_KW,
    CHAR_N_KW,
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

/// Keywords C++ shares with C.
const C_KEYWORDS: TokenSet = TokenSet::new(&[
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
    ATOMIC_KW,
    COMPLEX_KW,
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

/// Every keyword.
pub const KEYWORDS: TokenSet = C_KEYWORDS.union(TokenSet::new(&[
    CLASS_KW,
    NAMESPACE_KW,
    TEMPLATE_KW,
    TYPENAME_KW,
    PUBLIC_KW,
    PRIVATE_KW,
    PROTECTED_KW,
    VIRTUAL_KW,
    FRIEND_KW,
    OPERATOR_KW,
    NEW_KW,
    DELETE_KW,
    THIS_KW,
    THROW_KW,
    TRY_KW,
    CATCH_KW,
    USING_KW,
    EXPLICIT_KW,
    MUTABLE_KW,
    DECLTYPE_KW,
    NOEXCEPT_KW,
    CONCEPT_KW,
    REQUIRES_KW,
    CO_AWAIT_KW,
    CO_YIELD_KW,
    CO_RETURN_KW,
    CONSTEVAL_KW,
    CONSTINIT_KW,
    EXPORT_KW,
    CAST_KW,
    TYPEID_KW,
    CHAR_N_KW,
]));

/// Keywords that name a type, or a part of one, by themselves. `auto` is one in C++.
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
    AUTO_KW,
    CHAR_N_KW,
]);

/// Type qualifiers.
pub const QUALIFIERS: TokenSet = TokenSet::new(&[CONST_KW, VOLATILE_KW, RESTRICT_KW, ATOMIC_KW]);

/// Storage classes and function specifiers.
pub const STORAGE: TokenSet = TokenSet::new(&[
    EXTERN_KW,
    REGISTER_KW,
    STATIC_KW,
    TYPEDEF_KW,
    THREAD_LOCAL_KW,
    CONSTEXPR_KW,
    CONSTEVAL_KW,
    CONSTINIT_KW,
    INLINE_KW,
    NORETURN_KW,
    EXTENSION_KW,
    VIRTUAL_KW,
    EXPLICIT_KW,
    FRIEND_KW,
    MUTABLE_KW,
]);

/// Literal tokens, the keywords `true`, `false` and `nullptr` included.
pub const LITERALS: TokenSet =
    TokenSet::new(&[INT_LITERAL, FLOAT_LITERAL, CHAR_LITERAL, STRING_LITERAL, TRUE_KW, FALSE_KW, NULLPTR_KW]);

/// The keyword spelled `word`, if any, or the operator an alternative token stands for.
#[allow(clippy::too_many_lines, reason = "a table of keywords, which reads best in one piece")]
pub(crate) fn keyword(word: &[u8]) -> Option<SyntaxKind> {
    // Keywords are lowercase or start with an underscore, and are 2 to 30 bytes long.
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
            b"__decltype" => DECLTYPE_KW,
            b"_Atomic" => ATOMIC_KW,
            b"_Complex" | b"__complex" | b"__complex__" => COMPLEX_KW,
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
            b"and" => AMP2,
            b"and_eq" => AMP_EQ,
            _ => return None,
        },
        b'b' => match word {
            b"break" => BREAK_KW,
            b"bool" => BOOL_KW,
            b"bitand" => AMP,
            b"bitor" => PIPE,
            _ => return None,
        },
        b'c' => match word {
            b"case" => CASE_KW,
            b"char" => CHAR_KW,
            b"const" => CONST_KW,
            b"continue" => CONTINUE_KW,
            b"constexpr" => CONSTEXPR_KW,
            b"class" => CLASS_KW,
            b"catch" => CATCH_KW,
            b"concept" => CONCEPT_KW,
            b"co_await" => CO_AWAIT_KW,
            b"co_yield" => CO_YIELD_KW,
            b"co_return" => CO_RETURN_KW,
            b"consteval" => CONSTEVAL_KW,
            b"constinit" => CONSTINIT_KW,
            b"const_cast" => CAST_KW,
            b"char8_t" | b"char16_t" | b"char32_t" => CHAR_N_KW,
            b"compl" => TILDE,
            _ => return None,
        },
        b'd' => match word {
            b"default" => DEFAULT_KW,
            b"do" => DO_KW,
            b"double" => DOUBLE_KW,
            b"delete" => DELETE_KW,
            b"decltype" => DECLTYPE_KW,
            b"dynamic_cast" => CAST_KW,
            _ => return None,
        },
        b'e' => match word {
            b"else" => ELSE_KW,
            b"enum" => ENUM_KW,
            b"extern" => EXTERN_KW,
            b"explicit" => EXPLICIT_KW,
            b"export" => EXPORT_KW,
            _ => return None,
        },
        b'f' => match word {
            b"float" => FLOAT_KW,
            b"for" => FOR_KW,
            b"false" => FALSE_KW,
            b"friend" => FRIEND_KW,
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
        b'm' => match word {
            b"mutable" => MUTABLE_KW,
            _ => return None,
        },
        b'n' => match word {
            b"nullptr" => NULLPTR_KW,
            b"namespace" => NAMESPACE_KW,
            b"new" => NEW_KW,
            b"noexcept" => NOEXCEPT_KW,
            b"not" => BANG,
            b"not_eq" => NEQ,
            _ => return None,
        },
        b'o' => match word {
            b"operator" => OPERATOR_KW,
            b"or" => PIPE2,
            b"or_eq" => PIPE_EQ,
            _ => return None,
        },
        b'p' => match word {
            b"public" => PUBLIC_KW,
            b"private" => PRIVATE_KW,
            b"protected" => PROTECTED_KW,
            _ => return None,
        },
        b'r' => match word {
            b"register" => REGISTER_KW,
            b"return" => RETURN_KW,
            b"requires" => REQUIRES_KW,
            b"reinterpret_cast" => CAST_KW,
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
            b"static_cast" => CAST_KW,
            _ => return None,
        },
        b't' => match word {
            b"typedef" => TYPEDEF_KW,
            b"thread_local" => THREAD_LOCAL_KW,
            b"true" => TRUE_KW,
            b"template" => TEMPLATE_KW,
            b"typename" => TYPENAME_KW,
            b"this" => THIS_KW,
            b"throw" => THROW_KW,
            b"try" => TRY_KW,
            b"typeid" => TYPEID_KW,
            _ => return None,
        },
        b'u' => match word {
            b"union" => UNION_KW,
            b"unsigned" => UNSIGNED_KW,
            b"using" => USING_KW,
            _ => return None,
        },
        b'v' => match word {
            b"void" => VOID_KW,
            b"volatile" => VOLATILE_KW,
            b"virtual" => VIRTUAL_KW,
            _ => return None,
        },
        b'w' => match word {
            b"while" => WHILE_KW,
            b"wchar_t" => CHAR_N_KW,
            _ => return None,
        },
        b'x' => match word {
            b"xor" => CARET,
            b"xor_eq" => CARET_EQ,
            _ => return None,
        },
        _ => return None,
    };
    Some(kind)
}
