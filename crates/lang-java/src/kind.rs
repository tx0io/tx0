//! Token, trivia and node kinds of Java.
//!
//! Some conventions hold throughout:
//!
//! - Keywords have kinds of their own, including the contextual ones such as `var`,
//!   `record`, `yield` and the module keywords. Where a contextual keyword is used as a
//!   name, its token keeps the keyword kind; [`NAME_TOKENS`] lists every kind that can be a
//!   name. `non-sealed` is the three tokens `non`, `-` and `sealed` with nothing between
//!   them, inside the modifiers.
//! - `<` is a single token, and so are `<=`, `<<` and `<<=`. `>` is always a single token:
//!   the operators `>=`, `>>`, `>>=`, `>>>` and `>>>=` are runs of adjacent `>` and `=`
//!   tokens with nothing between them, so that `>>` can also close two lists of type
//!   arguments.
//! - Unicode escapes such as `A` are read as the characters they stand for, before
//!   the text is split into tokens, as the language specifies. Tokens and trivia still
//!   cover the text as written.
//! - Declared names are `NAME` nodes; simple names used in expressions are `NAME_REF`
//!   nodes. Member names after `.`, the names in types and the parts of qualified names
//!   are bare tokens.
//! - Modifiers and annotations before a declaration are grouped in a `MODIFIERS` node,
//!   which is left out when there are none.
//! - A qualified name such as `a.b.c` in an expression is a chain of `FIELD_ACCESS` nodes,
//!   as in the compiler; whether `a` is a package, a type or a variable is decided later.
//!
//! Node shapes, informally:
//!
//! ```text
//! SOURCE_FILE      = PACKAGE_DECL? IMPORT_DECL* (TypeDecl | FIELD_DECL | METHOD_DECL | ';')* | ... MODULE_DECL
//! PACKAGE_DECL     = ANNOTATION* 'package' QUALIFIED_NAME ';'
//! IMPORT_DECL      = 'import' ('static' | 'module')? QUALIFIED_NAME ('.' '*')? ';'
//! QUALIFIED_NAME   = IDENT ('.' IDENT)*
//! MODULE_DECL      = ANNOTATION* 'open'? 'module' QUALIFIED_NAME '{' Directive* '}'
//! REQUIRES_DIRECTIVE = 'requires' ('transitive' | 'static')* QUALIFIED_NAME ';'
//! EXPORTS_DIRECTIVE  = 'exports' QUALIFIED_NAME ('to' QUALIFIED_NAME (',' QUALIFIED_NAME)*)? ';', and OPENS_DIRECTIVE alike
//! USES_DIRECTIVE   = 'uses' QUALIFIED_NAME ';'
//! PROVIDES_DIRECTIVE = 'provides' QUALIFIED_NAME 'with' QUALIFIED_NAME (',' QUALIFIED_NAME)* ';'
//! MODIFIERS        = (ANNOTATION | 'public' | 'static' | 'final' | 'sealed' | 'non' '-' 'sealed' | ...)+
//! CLASS_DECL       = MODIFIERS? 'class' NAME TYPE_PARAMS? EXTENDS_CLAUSE? IMPLEMENTS_CLAUSE? PERMITS_CLAUSE? CLASS_BODY
//! INTERFACE_DECL   = MODIFIERS? 'interface' NAME TYPE_PARAMS? EXTENDS_CLAUSE? PERMITS_CLAUSE? CLASS_BODY
//! ANNOTATION_TYPE_DECL = MODIFIERS? '@' 'interface' NAME CLASS_BODY
//! ENUM_DECL        = MODIFIERS? 'enum' NAME IMPLEMENTS_CLAUSE? ENUM_BODY
//! ENUM_BODY        = '{' (ENUM_CONSTANT ','?)* (';' Member*)? '}'
//! ENUM_CONSTANT    = MODIFIERS? NAME ARG_LIST? CLASS_BODY?
//! RECORD_DECL      = MODIFIERS? 'record' NAME TYPE_PARAMS? RECORD_HEADER IMPLEMENTS_CLAUSE? CLASS_BODY
//! RECORD_HEADER    = '(' (RECORD_COMPONENT (',' RECORD_COMPONENT)*)? ')'
//! RECORD_COMPONENT = MODIFIERS? Type (ANNOTATION* '...')? NAME
//! EXTENDS_CLAUSE   = 'extends' Type (',' Type)*, and IMPLEMENTS_CLAUSE, PERMITS_CLAUSE, THROWS_CLAUSE alike
//! CLASS_BODY       = '{' Member* '}', where a member is a declaration, an INITIALIZER or ';'
//! FIELD_DECL       = MODIFIERS? Type DECLARATOR (',' DECLARATOR)* ';'
//! DECLARATOR       = NAME DIMS? ('=' (Expr | ARRAY_INIT))?
//! METHOD_DECL      = MODIFIERS? TYPE_PARAMS? Type NAME PARAM_LIST DIMS? THROWS_CLAUSE? (BLOCK | DEFAULT_VALUE? ';')
//! DEFAULT_VALUE    = 'default' ElementValue
//! CONSTRUCTOR_DECL = MODIFIERS? TYPE_PARAMS? NAME PARAM_LIST THROWS_CLAUSE? BLOCK
//! COMPACT_CONSTRUCTOR_DECL = MODIFIERS? NAME BLOCK
//! INITIALIZER      = 'static'? BLOCK
//! PARAM_LIST       = '(' ((PARAM | RECEIVER_PARAM) (',' PARAM)*)? ')'
//! PARAM            = MODIFIERS? Type (ANNOTATION* '...')? NAME DIMS?, or a bare NAME in a lambda
//! RECEIVER_PARAM   = MODIFIERS? Type (IDENT '.')? 'this'
//! TYPE_PARAMS      = '<' TYPE_PARAM (',' TYPE_PARAM)* '>'
//! TYPE_PARAM       = MODIFIERS? NAME ('extends' Type ('&' Type)*)?
//! ANNOTATION       = '@' QUALIFIED_NAME ANNOTATION_ARGS?
//! ANNOTATION_ARGS  = '(' (ELEMENT_VALUE_PAIR (',' ELEMENT_VALUE_PAIR)* | ElementValue)? ')'
//! ELEMENT_VALUE_PAIR = IDENT '=' ElementValue
//! ElementValue     = Expr | ANNOTATION | ELEMENT_VALUE_ARRAY
//! ELEMENT_VALUE_ARRAY = '{' (ElementValue (',' ElementValue)*)? ','? '}'
//!
//! PRIMITIVE_TYPE   = ANNOTATION* ('int' | 'boolean' | ... | 'void')
//! CLASS_TYPE       = ANNOTATION* IDENT TYPE_ARGS? ('.' ANNOTATION* IDENT TYPE_ARGS?)*
//! VAR_TYPE         = 'var', the type of a local variable or lambda parameter left to inference
//! ARRAY_TYPE       = Type DIMS
//! DIMS             = (ANNOTATION* '[' ']')+
//! TYPE_ARGS        = '<' ((Type | WILDCARD) (',' (Type | WILDCARD))*)? '>', empty for the diamond
//! WILDCARD         = ANNOTATION* '?' (('extends' | 'super') Type)?
//! INTERSECTION_TYPE = Type ('&' Type)+, in casts
//! UNION_TYPE       = Type ('|' Type)+, in catch clauses
//!
//! BLOCK            = '{' Stmt* '}'
//! LOCAL_VAR_DECL   = MODIFIERS? Type DECLARATOR (',' DECLARATOR)* ';'?, without ';' in for loops
//! EXPR_STMT        = Expr ';'
//! LABELED_STMT     = NAME ':' Stmt
//! IF_STMT          = 'if' '(' Expr ')' Stmt ('else' Stmt)?, where `else if` nests an IF_STMT
//! WHILE_STMT       = 'while' '(' Expr ')' Stmt
//! DO_STMT          = 'do' Stmt 'while' '(' Expr ')' ';'
//! FOR_STMT         = 'for' '(' FOR_INIT? ';' Expr? ';' FOR_UPDATE? ')' Stmt
//! FOR_INIT         = LOCAL_VAR_DECL | Expr (',' Expr)*, and FOR_UPDATE = Expr (',' Expr)*
//! FOREACH_STMT     = 'for' '(' LOCAL_VAR_DECL ':' Expr ')' Stmt
//! SWITCH_STMT      = 'switch' '(' Expr ')' SWITCH_BLOCK, and SWITCH_EXPR alike
//! SWITCH_BLOCK     = '{' (SWITCH_GROUP | SWITCH_RULE)* '}'
//! SWITCH_GROUP     = SWITCH_LABEL ':' Stmt*, one per label as in the compiler
//! SWITCH_RULE      = SWITCH_LABEL '->' (EXPR_STMT | BLOCK | THROW_STMT)
//! SWITCH_LABEL     = 'case' CaseItem (',' CaseItem)* GUARD? | 'default'
//! CaseItem         = Expr | Pattern | 'default'
//! GUARD            = 'when' Expr
//! BREAK_STMT       = 'break' IDENT? ';', and CONTINUE_STMT alike
//! RETURN_STMT      = 'return' Expr? ';'
//! THROW_STMT       = 'throw' Expr ';', and YIELD_STMT alike
//! ASSERT_STMT      = 'assert' Expr (':' Expr)? ';'
//! SYNCHRONIZED_STMT = 'synchronized' '(' Expr ')' BLOCK
//! TRY_STMT         = 'try' RESOURCE_SPEC? BLOCK CATCH_CLAUSE* FINALLY_CLAUSE?
//! RESOURCE_SPEC    = '(' RESOURCE (';' RESOURCE)* ';'? ')'
//! RESOURCE         = MODIFIERS? Type NAME '=' Expr | Expr
//! CATCH_CLAUSE     = 'catch' '(' PARAM ')' BLOCK
//! FINALLY_CLAUSE   = 'finally' BLOCK
//! EMPTY_STMT       = ';'
//!
//! LITERAL          = INT_LITERAL | FLOAT_LITERAL | CHAR_LITERAL | STRING_LITERAL | TEXT_BLOCK | 'true' | 'false' | 'null'
//! THIS_EXPR        = (Expr '.')? 'this', and SUPER_EXPR alike
//! FIELD_ACCESS     = Expr '.' IDENT
//! METHOD_CALL      = (Expr '.' TYPE_ARGS?)? (IDENT | 'this' | 'super') ARG_LIST, or TYPE_ARGS before 'this' or 'super'
//! ARG_LIST         = '(' (Expr (',' Expr)*)? ')'
//! ARRAY_ACCESS     = Expr '[' Expr ']'
//! NEW_EXPR         = (Expr '.')? 'new' TYPE_ARGS? CLASS_TYPE ARG_LIST CLASS_BODY?
//! NEW_ARRAY_EXPR   = 'new' Type DIM_EXPR+ DIMS? | 'new' ARRAY_TYPE ARRAY_INIT
//! DIM_EXPR         = ANNOTATION* '[' Expr ']'
//! ARRAY_INIT       = '{' ((Expr | ARRAY_INIT) (',' (Expr | ARRAY_INIT))*)? ','? '}'
//! CLASS_LITERAL    = (Type | Expr) '.' 'class'
//! METHOD_REF       = (Type | Expr) '::' TYPE_ARGS? (IDENT | 'new')
//! LAMBDA_EXPR      = (PARAM | PARAM_LIST) '->' (Expr | BLOCK)
//! PAREN_EXPR       = '(' Expr ')'
//! CAST_EXPR        = '(' (Type | INTERSECTION_TYPE) ')' Expr
//! PREFIX_EXPR      = ('++' | '--' | '+' | '-' | '!' | '~') Expr, and POSTFIX_EXPR alike
//! BINARY_EXPR      = Expr Operator Expr, where an operator may be several adjacent tokens
//! ASSIGN_EXPR      = Expr AssignOperator Expr
//! CONDITIONAL_EXPR = Expr '?' Expr ':' Expr
//! INSTANCEOF_EXPR  = Expr 'instanceof' (MODIFIERS? Type | Pattern)
//! TYPE_PATTERN     = MODIFIERS? Type NAME
//! RECORD_PATTERN   = Type '(' (Pattern (',' Pattern)*)? ')'
//! UNNAMED_PATTERN  = '_'
//! ```

use tx0_syntax::{SyntaxKind, TokenSet};

tx0_syntax::kinds! {
    names: KIND_NAMES, descriptions: KIND_DESCRIPTIONS;

    WHITESPACE: "whitespace",
    LINE_COMMENT: "comment",
    BLOCK_COMMENT: "comment",
    DOC_COMMENT: "documentation comment",

    IDENT: "identifier",
    INT_LITERAL: "integer literal",
    FLOAT_LITERAL: "floating-point literal",
    CHAR_LITERAL: "character literal",
    STRING_LITERAL: "string literal",
    TEXT_BLOCK: "text block",

    ABSTRACT_KW: "`abstract`",
    ASSERT_KW: "`assert`",
    BOOLEAN_KW: "`boolean`",
    BREAK_KW: "`break`",
    BYTE_KW: "`byte`",
    CASE_KW: "`case`",
    CATCH_KW: "`catch`",
    CHAR_KW: "`char`",
    CLASS_KW: "`class`",
    CONST_KW: "`const`",
    CONTINUE_KW: "`continue`",
    DEFAULT_KW: "`default`",
    DO_KW: "`do`",
    DOUBLE_KW: "`double`",
    ELSE_KW: "`else`",
    ENUM_KW: "`enum`",
    EXTENDS_KW: "`extends`",
    FINAL_KW: "`final`",
    FINALLY_KW: "`finally`",
    FLOAT_KW: "`float`",
    FOR_KW: "`for`",
    GOTO_KW: "`goto`",
    IF_KW: "`if`",
    IMPLEMENTS_KW: "`implements`",
    IMPORT_KW: "`import`",
    INSTANCEOF_KW: "`instanceof`",
    INT_KW: "`int`",
    INTERFACE_KW: "`interface`",
    LONG_KW: "`long`",
    NATIVE_KW: "`native`",
    NEW_KW: "`new`",
    PACKAGE_KW: "`package`",
    PRIVATE_KW: "`private`",
    PROTECTED_KW: "`protected`",
    PUBLIC_KW: "`public`",
    RETURN_KW: "`return`",
    SHORT_KW: "`short`",
    STATIC_KW: "`static`",
    STRICTFP_KW: "`strictfp`",
    SUPER_KW: "`super`",
    SWITCH_KW: "`switch`",
    SYNCHRONIZED_KW: "`synchronized`",
    THIS_KW: "`this`",
    THROW_KW: "`throw`",
    THROWS_KW: "`throws`",
    TRANSIENT_KW: "`transient`",
    TRY_KW: "`try`",
    VOID_KW: "`void`",
    VOLATILE_KW: "`volatile`",
    WHILE_KW: "`while`",
    UNDERSCORE: "`_`",
    TRUE_KW: "`true`",
    FALSE_KW: "`false`",
    NULL_KW: "`null`",

    EXPORTS_KW: "`exports`",
    MODULE_KW: "`module`",
    OPEN_KW: "`open`",
    OPENS_KW: "`opens`",
    PERMITS_KW: "`permits`",
    PROVIDES_KW: "`provides`",
    RECORD_KW: "`record`",
    REQUIRES_KW: "`requires`",
    SEALED_KW: "`sealed`",
    TO_KW: "`to`",
    TRANSITIVE_KW: "`transitive`",
    USES_KW: "`uses`",
    VAR_KW: "`var`",
    WHEN_KW: "`when`",
    WITH_KW: "`with`",
    YIELD_KW: "`yield`",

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
    AT: "`@`",
    COLON2: "`::`",
    EQ: "`=`",
    GT: "`>`",
    LT: "`<`",
    BANG: "`!`",
    TILDE: "`~`",
    QUESTION: "`?`",
    COLON: "`:`",
    ARROW: "`->`",
    EQ2: "`==`",
    LT_EQ: "`<=`",
    NEQ: "`!=`",
    AMP2: "`&&`",
    PIPE2: "`||`",
    PLUS2: "`++`",
    MINUS2: "`--`",
    PLUS: "`+`",
    MINUS: "`-`",
    STAR: "`*`",
    SLASH: "`/`",
    AMP: "`&`",
    PIPE: "`|`",
    CARET: "`^`",
    PERCENT: "`%`",
    LT2: "`<<`",
    PLUS_EQ: "`+=`",
    MINUS_EQ: "`-=`",
    STAR_EQ: "`*=`",
    SLASH_EQ: "`/=`",
    AMP_EQ: "`&=`",
    PIPE_EQ: "`|=`",
    CARET_EQ: "`^=`",
    PERCENT_EQ: "`%=`",
    LT2_EQ: "`<<=`",

    SOURCE_FILE: "source file",

    PACKAGE_DECL: "package declaration",
    IMPORT_DECL: "import declaration",
    QUALIFIED_NAME: "qualified name",
    MODULE_DECL: "module declaration",
    REQUIRES_DIRECTIVE: "requires directive",
    EXPORTS_DIRECTIVE: "exports directive",
    OPENS_DIRECTIVE: "opens directive",
    USES_DIRECTIVE: "uses directive",
    PROVIDES_DIRECTIVE: "provides directive",

    MODIFIERS: "modifiers",
    ANNOTATION: "annotation",
    ANNOTATION_ARGS: "annotation arguments",
    ELEMENT_VALUE_PAIR: "element value pair",
    ELEMENT_VALUE_ARRAY: "element value array",
    CLASS_DECL: "class declaration",
    INTERFACE_DECL: "interface declaration",
    ANNOTATION_TYPE_DECL: "annotation interface declaration",
    ENUM_DECL: "enum declaration",
    ENUM_BODY: "enum body",
    ENUM_CONSTANT: "enum constant",
    RECORD_DECL: "record declaration",
    RECORD_HEADER: "record header",
    RECORD_COMPONENT: "record component",
    EXTENDS_CLAUSE: "extends clause",
    IMPLEMENTS_CLAUSE: "implements clause",
    PERMITS_CLAUSE: "permits clause",
    THROWS_CLAUSE: "throws clause",
    CLASS_BODY: "class body",
    FIELD_DECL: "field declaration",
    DECLARATOR: "variable",
    METHOD_DECL: "method declaration",
    DEFAULT_VALUE: "default value",
    CONSTRUCTOR_DECL: "constructor declaration",
    COMPACT_CONSTRUCTOR_DECL: "compact constructor declaration",
    INITIALIZER: "initializer",
    PARAM_LIST: "parameters",
    PARAM: "parameter",
    RECEIVER_PARAM: "receiver parameter",
    TYPE_PARAMS: "type parameters",
    TYPE_PARAM: "type parameter",
    NAME: "name",

    PRIMITIVE_TYPE: "primitive type",
    CLASS_TYPE: "class type",
    VAR_TYPE: "`var`",
    ARRAY_TYPE: "array type",
    DIMS: "array dimensions",
    TYPE_ARGS: "type arguments",
    WILDCARD: "wildcard",
    INTERSECTION_TYPE: "intersection type",
    UNION_TYPE: "union type",

    BLOCK: "block",
    LOCAL_VAR_DECL: "local variable declaration",
    EXPR_STMT: "expression statement",
    LABELED_STMT: "labeled statement",
    IF_STMT: "if statement",
    WHILE_STMT: "while statement",
    DO_STMT: "do statement",
    FOR_STMT: "for statement",
    FOR_INIT: "for initializer",
    FOR_UPDATE: "for update",
    FOREACH_STMT: "enhanced for statement",
    SWITCH_STMT: "switch statement",
    SWITCH_BLOCK: "switch block",
    SWITCH_GROUP: "switch case",
    SWITCH_RULE: "switch rule",
    SWITCH_LABEL: "switch label",
    GUARD: "guard",
    BREAK_STMT: "break statement",
    CONTINUE_STMT: "continue statement",
    RETURN_STMT: "return statement",
    THROW_STMT: "throw statement",
    YIELD_STMT: "yield statement",
    ASSERT_STMT: "assert statement",
    SYNCHRONIZED_STMT: "synchronized statement",
    TRY_STMT: "try statement",
    RESOURCE_SPEC: "resources",
    RESOURCE: "resource",
    CATCH_CLAUSE: "catch clause",
    FINALLY_CLAUSE: "finally clause",
    EMPTY_STMT: "empty statement",

    NAME_REF: "name",
    LITERAL: "literal",
    THIS_EXPR: "`this`",
    SUPER_EXPR: "`super`",
    FIELD_ACCESS: "field access",
    METHOD_CALL: "method call",
    ARG_LIST: "arguments",
    ARRAY_ACCESS: "array access",
    NEW_EXPR: "instance creation",
    NEW_ARRAY_EXPR: "array creation",
    DIM_EXPR: "array dimension",
    ARRAY_INIT: "array initializer",
    CLASS_LITERAL: "class literal",
    METHOD_REF: "method reference",
    LAMBDA_EXPR: "lambda expression",
    PAREN_EXPR: "parenthesized expression",
    CAST_EXPR: "cast",
    PREFIX_EXPR: "prefix expression",
    POSTFIX_EXPR: "postfix expression",
    BINARY_EXPR: "binary expression",
    ASSIGN_EXPR: "assignment",
    CONDITIONAL_EXPR: "conditional expression",
    INSTANCEOF_EXPR: "instanceof expression",
    SWITCH_EXPR: "switch expression",
    TYPE_PATTERN: "type pattern",
    RECORD_PATTERN: "record pattern",
    UNNAMED_PATTERN: "unnamed pattern",
}

/// Tokens whose text is part of the syntax fingerprint.
pub(crate) const TEXT_KINDS: TokenSet = TokenSet::new(&[
    IDENT,
    INT_LITERAL,
    FLOAT_LITERAL,
    CHAR_LITERAL,
    STRING_LITERAL,
    TEXT_BLOCK,
    SyntaxKind::UNKNOWN,
]);

/// Keywords that are reserved words, including the literals `true`, `false` and `null` and
/// the underscore: they can never be names.
pub const RESERVED_WORDS: TokenSet = TokenSet::new(&[
    ABSTRACT_KW,
    ASSERT_KW,
    BOOLEAN_KW,
    BREAK_KW,
    BYTE_KW,
    CASE_KW,
    CATCH_KW,
    CHAR_KW,
    CLASS_KW,
    CONST_KW,
    CONTINUE_KW,
    DEFAULT_KW,
    DO_KW,
    DOUBLE_KW,
    ELSE_KW,
    ENUM_KW,
    EXTENDS_KW,
    FINAL_KW,
    FINALLY_KW,
    FLOAT_KW,
    FOR_KW,
    GOTO_KW,
    IF_KW,
    IMPLEMENTS_KW,
    IMPORT_KW,
    INSTANCEOF_KW,
    INT_KW,
    INTERFACE_KW,
    LONG_KW,
    NATIVE_KW,
    NEW_KW,
    PACKAGE_KW,
    PRIVATE_KW,
    PROTECTED_KW,
    PUBLIC_KW,
    RETURN_KW,
    SHORT_KW,
    STATIC_KW,
    STRICTFP_KW,
    SUPER_KW,
    SWITCH_KW,
    SYNCHRONIZED_KW,
    THIS_KW,
    THROW_KW,
    THROWS_KW,
    TRANSIENT_KW,
    TRY_KW,
    VOID_KW,
    VOLATILE_KW,
    WHILE_KW,
    UNDERSCORE,
    TRUE_KW,
    FALSE_KW,
    NULL_KW,
]);

/// Contextual keywords: keywords only in some positions, and names everywhere else.
pub const CONTEXTUAL_KEYWORDS: TokenSet = TokenSet::new(&[
    EXPORTS_KW,
    MODULE_KW,
    OPEN_KW,
    OPENS_KW,
    PERMITS_KW,
    PROVIDES_KW,
    RECORD_KW,
    REQUIRES_KW,
    SEALED_KW,
    TO_KW,
    TRANSITIVE_KW,
    USES_KW,
    VAR_KW,
    WHEN_KW,
    WITH_KW,
    YIELD_KW,
]);

/// Every token kind that can be a name: identifiers and contextual keywords.
pub const NAME_TOKENS: TokenSet = CONTEXTUAL_KEYWORDS.union(TokenSet::new(&[IDENT]));

/// Every keyword, reserved or contextual.
pub const KEYWORDS: TokenSet = RESERVED_WORDS.union(CONTEXTUAL_KEYWORDS);

/// The primitive types, and `void`.
pub const PRIMITIVE_TYPES: TokenSet =
    TokenSet::new(&[BOOLEAN_KW, BYTE_KW, CHAR_KW, SHORT_KW, INT_KW, LONG_KW, FLOAT_KW, DOUBLE_KW, VOID_KW]);

/// Literal tokens, the keywords `true`, `false` and `null` included.
pub const LITERALS: TokenSet = TokenSet::new(&[
    INT_LITERAL,
    FLOAT_LITERAL,
    CHAR_LITERAL,
    STRING_LITERAL,
    TEXT_BLOCK,
    TRUE_KW,
    FALSE_KW,
    NULL_KW,
]);

/// The keyword spelled `word`, if any.
pub(crate) fn keyword(word: &[u8]) -> Option<SyntaxKind> {
    // Keywords are lowercase, or the underscore. Most identifiers fail on the first byte or
    // on the length; the others are compared with the few keywords of their first letter.
    let first = *word.first()?;
    if !first.is_ascii_lowercase() {
        return (word == b"_").then_some(UNDERSCORE);
    }
    if !(2..=12).contains(&word.len()) {
        return None;
    }
    let candidates = KEYWORDS_BY_LETTER[usize::from(first - b'a')];
    candidates.iter().find(|(text, _)| *text == word).map(|&(_, kind)| kind)
}

type Keywords = &'static [(&'static [u8], SyntaxKind)];

/// Keywords by their first letter, `a` to `z`.
static KEYWORDS_BY_LETTER: [Keywords; 26] = [
    &[(b"abstract", ABSTRACT_KW), (b"assert", ASSERT_KW)],
    &[(b"boolean", BOOLEAN_KW), (b"break", BREAK_KW), (b"byte", BYTE_KW)],
    &[
        (b"case", CASE_KW),
        (b"catch", CATCH_KW),
        (b"char", CHAR_KW),
        (b"class", CLASS_KW),
        (b"const", CONST_KW),
        (b"continue", CONTINUE_KW),
    ],
    &[(b"default", DEFAULT_KW), (b"do", DO_KW), (b"double", DOUBLE_KW)],
    &[(b"else", ELSE_KW), (b"enum", ENUM_KW), (b"exports", EXPORTS_KW), (b"extends", EXTENDS_KW)],
    &[
        (b"false", FALSE_KW),
        (b"final", FINAL_KW),
        (b"finally", FINALLY_KW),
        (b"float", FLOAT_KW),
        (b"for", FOR_KW),
    ],
    &[(b"goto", GOTO_KW)],
    &[],
    &[
        (b"if", IF_KW),
        (b"implements", IMPLEMENTS_KW),
        (b"import", IMPORT_KW),
        (b"instanceof", INSTANCEOF_KW),
        (b"int", INT_KW),
        (b"interface", INTERFACE_KW),
    ],
    &[],
    &[],
    &[(b"long", LONG_KW)],
    &[(b"module", MODULE_KW)],
    &[(b"native", NATIVE_KW), (b"new", NEW_KW), (b"null", NULL_KW)],
    &[(b"open", OPEN_KW), (b"opens", OPENS_KW)],
    &[
        (b"package", PACKAGE_KW),
        (b"permits", PERMITS_KW),
        (b"private", PRIVATE_KW),
        (b"protected", PROTECTED_KW),
        (b"provides", PROVIDES_KW),
        (b"public", PUBLIC_KW),
    ],
    &[],
    &[(b"record", RECORD_KW), (b"requires", REQUIRES_KW), (b"return", RETURN_KW)],
    &[
        (b"sealed", SEALED_KW),
        (b"short", SHORT_KW),
        (b"static", STATIC_KW),
        (b"strictfp", STRICTFP_KW),
        (b"super", SUPER_KW),
        (b"switch", SWITCH_KW),
        (b"synchronized", SYNCHRONIZED_KW),
    ],
    &[
        (b"this", THIS_KW),
        (b"throw", THROW_KW),
        (b"throws", THROWS_KW),
        (b"to", TO_KW),
        (b"transient", TRANSIENT_KW),
        (b"transitive", TRANSITIVE_KW),
        (b"true", TRUE_KW),
        (b"try", TRY_KW),
    ],
    &[(b"uses", USES_KW)],
    &[(b"var", VAR_KW), (b"void", VOID_KW), (b"volatile", VOLATILE_KW)],
    &[(b"when", WHEN_KW), (b"while", WHILE_KW), (b"with", WITH_KW)],
    &[],
    &[(b"yield", YIELD_KW)],
    &[],
];
