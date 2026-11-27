//! Token, trivia and node kinds of Kotlin.
//!
//! Some conventions hold throughout:
//!
//! - Hard keywords, soft keywords and modifier keywords all have kinds of their own. Where a
//!   soft or modifier keyword is used as a name, as `value`, `data` or `get` often are, its
//!   token keeps the keyword kind; [`NAME_TOKENS`] lists every kind that can be a name.
//!   Backquoted names such as `` `is empty` `` are identifiers.
//! - `!in`, `!is` and `as?` are single tokens. `>` is a token of its own and so is `>=`;
//!   Kotlin has no shift operators, so `>>` never needs splitting.
//! - A string without templates is one `STRING_LITERAL` token. A string with templates is
//!   split: `STRING_START`, then `STRING_CONTENT` pieces, `DOLLAR` followed by a name or
//!   `this` for `$name`, `TEMPLATE_START` and `TEMPLATE_END` around the expression of
//!   `${...}`, and `STRING_END`.
//! - Newlines are trivia, but the parser looks at them: a newline ends a statement unless the
//!   statement cannot end there, and it keeps a following `(`, `[`, `{`, `++`, `--` or
//!   binary operator other than `.`, `?.`, `?:`, `&&`, `||` and `as` from continuing the
//!   expression before it, as the language specifies.
//! - Declared names are `NAME` nodes; simple names used in expressions are `NAME_REF`
//!   nodes. Member names after `.`, `?.` and `::`, the names in types and the parts of
//!   qualified names are bare tokens.
//! - Modifiers and annotations before a declaration are grouped in a `MODIFIERS` node,
//!   which is left out when there are none.
//! - Calls, member accesses and indexing chain from left to right: `a.b(c)` is a `CALL_EXPR`
//!   whose callee is the `DOT_EXPR` `a.b`. Trailing lambdas are children of the call.
//! - Local variables are `PROPERTY_DECL` nodes, as properties are; statements of blocks and
//!   lambdas are their direct children, without a wrapper.
//!
//! Node shapes, informally:
//!
//! ```text
//! SOURCE_FILE      = ANNOTATION* PACKAGE_HEADER? IMPORT_DIRECTIVE* (Decl | Stmt | ';')*
//! PACKAGE_HEADER   = MODIFIERS? 'package' QUALIFIED_NAME ';'?
//! IMPORT_DIRECTIVE = 'import' QUALIFIED_NAME ('.' '*' | IMPORT_ALIAS)? ';'?
//! IMPORT_ALIAS     = 'as' NAME
//! QUALIFIED_NAME   = IDENT ('.' IDENT)*
//! MODIFIERS        = (ANNOTATION | CONTEXT_PARAMS | 'public' | 'data' | 'suspend' | ...)+
//! ANNOTATION       = '@' (Target ':')? (USER_TYPE ARG_LIST? | '[' ANNOTATION_ENTRY* ']')
//! ANNOTATION_ENTRY = USER_TYPE ARG_LIST?
//! CONTEXT_PARAMS   = 'context' '(' ((PARAM | Type) (',' (PARAM | Type))*)? ')'
//! CLASS_DECL       = MODIFIERS? ('class' | 'fun'? 'interface') NAME TYPE_PARAMS? PRIMARY_CONSTRUCTOR?
//!                    (':' SUPERTYPE_LIST)? TYPE_CONSTRAINTS? CLASS_BODY?
//! OBJECT_DECL      = MODIFIERS? 'object' NAME? (':' SUPERTYPE_LIST)? CLASS_BODY?
//! PRIMARY_CONSTRUCTOR = (MODIFIERS? 'constructor')? PARAM_LIST
//! SUPERTYPE_LIST   = (SUPERTYPE | SUPERTYPE_CALL | DELEGATED_SUPERTYPE) (',' ...)*
//! SUPERTYPE        = Type, and SUPERTYPE_CALL = Type ARG_LIST, DELEGATED_SUPERTYPE = Type 'by' Expr
//! CLASS_BODY       = '{' (ENUM_ENTRY (',' ENUM_ENTRY)* ','? ';'?)? (Decl | ';')* '}'
//! ENUM_ENTRY       = MODIFIERS? NAME ARG_LIST? CLASS_BODY?
//! FUN_DECL         = MODIFIERS? 'fun' TYPE_PARAMS? (RECEIVER_TYPE '.')? NAME PARAM_LIST (':' Type)?
//!                    TYPE_CONSTRAINTS? (BLOCK | '=' Expr)?
//! PROPERTY_DECL    = MODIFIERS? ('val' | 'var') TYPE_PARAMS? (RECEIVER_TYPE '.')? (NAME | DESTRUCTURING)
//!                    (':' Type)? TYPE_CONSTRAINTS? ('=' Expr | PROPERTY_DELEGATE)? ';'? PROPERTY_ACCESSOR*
//! PROPERTY_DELEGATE = 'by' Expr
//! PROPERTY_ACCESSOR = MODIFIERS? ('get' | 'set') (PARAM_LIST (':' Type)? (BLOCK | '=' Expr))?
//! DESTRUCTURING    = '(' DESTRUCTURING_ENTRY (',' DESTRUCTURING_ENTRY)* ','? ')'
//! DESTRUCTURING_ENTRY = MODIFIERS? NAME (':' Type)?
//! TYPEALIAS_DECL   = MODIFIERS? 'typealias' NAME TYPE_PARAMS? '=' Type
//! INIT_BLOCK       = 'init' BLOCK
//! SECONDARY_CONSTRUCTOR = MODIFIERS? 'constructor' PARAM_LIST (':' CONSTRUCTOR_DELEGATION)? BLOCK?
//! CONSTRUCTOR_DELEGATION = ('this' | 'super') ARG_LIST
//! PARAM_LIST       = '(' (PARAM (',' PARAM)* ','?)? ')'
//! PARAM            = MODIFIERS? ('val' | 'var')? NAME ':' Type ('=' Expr)?, or in function types
//!                    (NAME ':')? Type, or in lambdas and loops (NAME | DESTRUCTURING) (':' Type)?
//! TYPE_PARAMS      = '<' TYPE_PARAM (',' TYPE_PARAM)* ','? '>'
//! TYPE_PARAM       = MODIFIERS? NAME (':' Type)?, with `in`, `out` and `reified` among the modifiers
//! TYPE_CONSTRAINTS = 'where' TYPE_CONSTRAINT (',' TYPE_CONSTRAINT)*
//! TYPE_CONSTRAINT  = ANNOTATION* IDENT ':' Type
//! RECEIVER_TYPE    = Type
//! NAME             = IDENT, or a keyword that can be a name
//!
//! USER_TYPE        = IDENT TYPE_ARGS? ('.' IDENT TYPE_ARGS?)*
//! TYPE_ARGS        = '<' TYPE_PROJECTION (',' TYPE_PROJECTION)* ','? '>'
//! TYPE_PROJECTION  = ('in' | 'out')? Type | '*'
//! NULLABLE_TYPE    = Type '?'
//! FUNCTION_TYPE    = (RECEIVER_TYPE '.')? PARAM_LIST '->' Type
//! PAREN_TYPE       = '(' Type ')'
//! INTERSECTION_TYPE = Type '&' Type
//! ANNOTATED_TYPE   = MODIFIERS Type, for annotations and `suspend` on a type
//!
//! BLOCK            = '{' (Stmt | ';')* '}'
//! Stmt             = Decl | ASSIGNMENT | FOR_STMT | WHILE_STMT | DO_WHILE_STMT | Expr
//! ASSIGNMENT       = Expr ('=' | '+=' | '-=' | '*=' | '/=' | '%=') Expr
//! FOR_STMT         = 'for' '(' (PARAM | DESTRUCTURING) 'in' Expr ')' Body?
//! WHILE_STMT       = 'while' '(' Expr ')' Body?
//! DO_WHILE_STMT    = 'do' Body? 'while' '(' Expr ')'
//! Body             = BLOCK | Stmt, the body of a loop, an `if` branch or a `when` entry
//!
//! LITERAL          = INT_LITERAL | FLOAT_LITERAL | CHAR_LITERAL | 'true' | 'false' | 'null'
//! STRING_TEMPLATE  = STRING_LITERAL | STRING_START (STRING_CONTENT | SHORT_TEMPLATE | LONG_TEMPLATE)* STRING_END
//! SHORT_TEMPLATE   = '$' (NAME_REF | THIS_EXPR)
//! LONG_TEMPLATE    = '${' Expr '}'
//! NAME_REF         = IDENT, or a keyword that can be a name
//! THIS_EXPR        = 'this' ('@' IDENT)?, and SUPER_EXPR = 'super' ('<' Type '>')? ('@' IDENT)?
//! PAREN_EXPR       = '(' Expr ')'
//! DOT_EXPR         = Expr '.' IDENT, and SAFE_EXPR = Expr '?.' IDENT
//! CALL_EXPR        = Expr TYPE_ARGS? ARG_LIST? (LAMBDA_EXPR | LABELED_EXPR | ANNOTATED_EXPR)*
//! ARG_LIST         = '(' (ARG (',' ARG)* ','?)? ')'
//! ARG              = (IDENT '=')? '*'? Expr
//! INDEX_EXPR       = Expr '[' Expr (',' Expr)* ','? ']'
//! CALLABLE_REF     = (Expr | Type)? '::' (IDENT | 'class')
//! POSTFIX_EXPR     = Expr ('++' | '--' | '!!')
//! PREFIX_EXPR      = ('-' | '+' | '!' | '++' | '--') Expr
//! BINARY_EXPR      = Expr Operator Expr, where an infix function call has its name as operator
//! IS_EXPR          = Expr ('is' | '!is') Type
//! AS_EXPR          = Expr ('as' | 'as?') Type
//! IF_EXPR          = 'if' '(' Expr ')' Body? ';'? ('else' Body?)?
//! WHEN_EXPR        = 'when' WHEN_SUBJECT? '{' WHEN_ENTRY* '}'
//! WHEN_SUBJECT     = '(' (PROPERTY_DECL | Expr) ')'
//! WHEN_ENTRY       = (WHEN_CONDITION (',' WHEN_CONDITION)* ','? WHEN_GUARD? | 'else') '->' Body ';'?
//! WHEN_CONDITION   = Expr | ('in' | '!in') Expr | ('is' | '!is') Type
//! WHEN_GUARD       = 'if' Expr
//! TRY_EXPR         = 'try' BLOCK CATCH_CLAUSE* FINALLY_CLAUSE?
//! CATCH_CLAUSE     = 'catch' '(' PARAM ','? ')' BLOCK
//! FINALLY_CLAUSE   = 'finally' BLOCK
//! LAMBDA_EXPR      = '{' (LAMBDA_PARAMS? '->')? (Stmt | ';')* '}'
//! LAMBDA_PARAMS    = PARAM (',' PARAM)* ','?
//! OBJECT_LITERAL   = 'object' (':' SUPERTYPE_LIST)? CLASS_BODY
//! ANON_FUN         = MODIFIERS? 'fun' (RECEIVER_TYPE '.')? PARAM_LIST (':' Type)? TYPE_CONSTRAINTS? (BLOCK | '=' Expr)?
//! RETURN_EXPR      = 'return' ('@' IDENT)? Expr?
//! BREAK_EXPR       = 'break' ('@' IDENT)?, and CONTINUE_EXPR alike
//! THROW_EXPR       = 'throw' Expr
//! LABELED_EXPR     = LABEL Expr
//! LABEL            = IDENT '@'
//! ANNOTATED_EXPR   = ANNOTATION+ Expr
//! COLLECTION_LITERAL = '[' (Expr (',' Expr)* ','?)? ']'
//! ```

use tx0_syntax::{SyntaxKind, TokenSet};

tx0_syntax::kinds! {
    names: KIND_NAMES, descriptions: KIND_DESCRIPTIONS;

    WHITESPACE: "whitespace",
    LINE_COMMENT: "comment",
    BLOCK_COMMENT: "comment",
    DOC_COMMENT: "documentation comment",
    SHEBANG: "shebang line",

    IDENT: "identifier",
    INT_LITERAL: "integer literal",
    FLOAT_LITERAL: "floating-point literal",
    CHAR_LITERAL: "character literal",
    STRING_LITERAL: "string literal",
    STRING_START: "start of a string",
    STRING_CONTENT: "string content",
    STRING_END: "end of a string",
    DOLLAR: "`$`",
    TEMPLATE_START: "`${`",
    TEMPLATE_END: "`}` of a template",

    AS_KW: "`as`",
    AS_SAFE: "`as?`",
    BREAK_KW: "`break`",
    CLASS_KW: "`class`",
    CONTINUE_KW: "`continue`",
    DO_KW: "`do`",
    ELSE_KW: "`else`",
    FALSE_KW: "`false`",
    FOR_KW: "`for`",
    FUN_KW: "`fun`",
    IF_KW: "`if`",
    IN_KW: "`in`",
    NOT_IN: "`!in`",
    INTERFACE_KW: "`interface`",
    IS_KW: "`is`",
    NOT_IS: "`!is`",
    NULL_KW: "`null`",
    OBJECT_KW: "`object`",
    PACKAGE_KW: "`package`",
    RETURN_KW: "`return`",
    SUPER_KW: "`super`",
    THIS_KW: "`this`",
    THROW_KW: "`throw`",
    TRUE_KW: "`true`",
    TRY_KW: "`try`",
    TYPEALIAS_KW: "`typealias`",
    TYPEOF_KW: "`typeof`",
    VAL_KW: "`val`",
    VAR_KW: "`var`",
    WHEN_KW: "`when`",
    WHILE_KW: "`while`",

    BY_KW: "`by`",
    CATCH_KW: "`catch`",
    CONSTRUCTOR_KW: "`constructor`",
    CONTEXT_KW: "`context`",
    DELEGATE_KW: "`delegate`",
    DYNAMIC_KW: "`dynamic`",
    FIELD_KW: "`field`",
    FILE_KW: "`file`",
    FINALLY_KW: "`finally`",
    GET_KW: "`get`",
    IMPORT_KW: "`import`",
    INIT_KW: "`init`",
    PARAM_KW: "`param`",
    PROPERTY_KW: "`property`",
    RECEIVER_KW: "`receiver`",
    SET_KW: "`set`",
    SETPARAM_KW: "`setparam`",
    VALUE_KW: "`value`",
    WHERE_KW: "`where`",

    ABSTRACT_KW: "`abstract`",
    ACTUAL_KW: "`actual`",
    ANNOTATION_KW: "`annotation`",
    COMPANION_KW: "`companion`",
    CONST_KW: "`const`",
    CROSSINLINE_KW: "`crossinline`",
    DATA_KW: "`data`",
    ENUM_KW: "`enum`",
    EXPECT_KW: "`expect`",
    EXTERNAL_KW: "`external`",
    FINAL_KW: "`final`",
    INFIX_KW: "`infix`",
    INLINE_KW: "`inline`",
    INNER_KW: "`inner`",
    INTERNAL_KW: "`internal`",
    LATEINIT_KW: "`lateinit`",
    NOINLINE_KW: "`noinline`",
    OPEN_KW: "`open`",
    OPERATOR_KW: "`operator`",
    OUT_KW: "`out`",
    OVERRIDE_KW: "`override`",
    PRIVATE_KW: "`private`",
    PROTECTED_KW: "`protected`",
    PUBLIC_KW: "`public`",
    REIFIED_KW: "`reified`",
    SEALED_KW: "`sealed`",
    SUSPEND_KW: "`suspend`",
    TAILREC_KW: "`tailrec`",
    VARARG_KW: "`vararg`",

    L_PAREN: "`(`",
    R_PAREN: "`)`",
    L_BRACE: "`{`",
    R_BRACE: "`}`",
    L_BRACK: "`[`",
    R_BRACK: "`]`",
    SEMICOLON: "`;`",
    COMMA: "`,`",
    DOT: "`.`",
    SAFE_DOT: "`?.`",
    COLON: "`:`",
    COLON2: "`::`",
    QUESTION: "`?`",
    ELVIS: "`?:`",
    AT: "`@`",
    ARROW: "`->`",
    RANGE: "`..`",
    RANGE_UNTIL: "`..<`",
    EQ: "`=`",
    EQ2: "`==`",
    EQ3: "`===`",
    NEQ: "`!=`",
    NEQ2: "`!==`",
    LT: "`<`",
    GT: "`>`",
    LT_EQ: "`<=`",
    GT_EQ: "`>=`",
    AMP2: "`&&`",
    PIPE2: "`||`",
    AMP: "`&`",
    BANG: "`!`",
    BANG2: "`!!`",
    PLUS: "`+`",
    MINUS: "`-`",
    STAR: "`*`",
    SLASH: "`/`",
    PERCENT: "`%`",
    PLUS2: "`++`",
    MINUS2: "`--`",
    PLUS_EQ: "`+=`",
    MINUS_EQ: "`-=`",
    STAR_EQ: "`*=`",
    SLASH_EQ: "`/=`",
    PERCENT_EQ: "`%=`",

    SOURCE_FILE: "source file",
    PACKAGE_HEADER: "package header",
    IMPORT_DIRECTIVE: "import directive",
    IMPORT_ALIAS: "import alias",
    QUALIFIED_NAME: "qualified name",

    MODIFIERS: "modifiers",
    ANNOTATION: "annotation",
    ANNOTATION_ENTRY: "annotation entry",
    CONTEXT_PARAMS: "context parameters",
    CLASS_DECL: "class declaration",
    OBJECT_DECL: "object declaration",
    PRIMARY_CONSTRUCTOR: "primary constructor",
    SUPERTYPE_LIST: "supertypes",
    SUPERTYPE: "supertype",
    SUPERTYPE_CALL: "supertype with constructor call",
    DELEGATED_SUPERTYPE: "delegated supertype",
    CLASS_BODY: "class body",
    ENUM_ENTRY: "enum entry",
    FUN_DECL: "function declaration",
    PROPERTY_DECL: "property declaration",
    PROPERTY_DELEGATE: "property delegate",
    PROPERTY_ACCESSOR: "property accessor",
    DESTRUCTURING: "destructuring declaration",
    DESTRUCTURING_ENTRY: "destructured variable",
    TYPEALIAS_DECL: "type alias",
    INIT_BLOCK: "initializer block",
    SECONDARY_CONSTRUCTOR: "secondary constructor",
    CONSTRUCTOR_DELEGATION: "constructor delegation",
    PARAM_LIST: "parameters",
    PARAM: "parameter",
    TYPE_PARAMS: "type parameters",
    TYPE_PARAM: "type parameter",
    TYPE_CONSTRAINTS: "type constraints",
    TYPE_CONSTRAINT: "type constraint",
    RECEIVER_TYPE: "receiver type",
    NAME: "name",

    USER_TYPE: "type",
    TYPE_ARGS: "type arguments",
    TYPE_PROJECTION: "type argument",
    NULLABLE_TYPE: "nullable type",
    FUNCTION_TYPE: "function type",
    PAREN_TYPE: "parenthesized type",
    INTERSECTION_TYPE: "intersection type",
    ANNOTATED_TYPE: "annotated type",

    BLOCK: "block",
    ASSIGNMENT: "assignment",
    FOR_STMT: "for loop",
    WHILE_STMT: "while loop",
    DO_WHILE_STMT: "do-while loop",

    LITERAL: "literal",
    STRING_TEMPLATE: "string",
    SHORT_TEMPLATE: "template",
    LONG_TEMPLATE: "template",
    NAME_REF: "name",
    THIS_EXPR: "`this`",
    SUPER_EXPR: "`super`",
    PAREN_EXPR: "parenthesized expression",
    DOT_EXPR: "member access",
    SAFE_EXPR: "safe member access",
    CALL_EXPR: "call",
    ARG_LIST: "arguments",
    ARG: "argument",
    INDEX_EXPR: "indexing",
    CALLABLE_REF: "callable reference",
    POSTFIX_EXPR: "postfix expression",
    PREFIX_EXPR: "prefix expression",
    BINARY_EXPR: "binary expression",
    IS_EXPR: "type check",
    AS_EXPR: "cast",
    IF_EXPR: "if expression",
    WHEN_EXPR: "when expression",
    WHEN_SUBJECT: "when subject",
    WHEN_ENTRY: "when entry",
    WHEN_CONDITION: "when condition",
    WHEN_GUARD: "when guard",
    TRY_EXPR: "try expression",
    CATCH_CLAUSE: "catch clause",
    FINALLY_CLAUSE: "finally clause",
    LAMBDA_EXPR: "lambda",
    LAMBDA_PARAMS: "lambda parameters",
    OBJECT_LITERAL: "object expression",
    ANON_FUN: "anonymous function",
    RETURN_EXPR: "return expression",
    BREAK_EXPR: "break expression",
    CONTINUE_EXPR: "continue expression",
    THROW_EXPR: "throw expression",
    LABELED_EXPR: "labeled expression",
    LABEL: "label",
    ANNOTATED_EXPR: "annotated expression",
    COLLECTION_LITERAL: "collection literal",
}

/// Tokens whose text is part of the syntax fingerprint.
pub(crate) const TEXT_KINDS: TokenSet = TokenSet::new(&[
    IDENT,
    INT_LITERAL,
    FLOAT_LITERAL,
    CHAR_LITERAL,
    STRING_LITERAL,
    STRING_CONTENT,
    SyntaxKind::UNKNOWN,
]);

/// Keywords that can never be names.
pub const HARD_KEYWORDS: TokenSet = TokenSet::new(&[
    AS_KW,
    AS_SAFE,
    BREAK_KW,
    CLASS_KW,
    CONTINUE_KW,
    DO_KW,
    ELSE_KW,
    FALSE_KW,
    FOR_KW,
    FUN_KW,
    IF_KW,
    IN_KW,
    NOT_IN,
    INTERFACE_KW,
    IS_KW,
    NOT_IS,
    NULL_KW,
    OBJECT_KW,
    PACKAGE_KW,
    RETURN_KW,
    SUPER_KW,
    THIS_KW,
    THROW_KW,
    TRUE_KW,
    TRY_KW,
    TYPEALIAS_KW,
    TYPEOF_KW,
    VAL_KW,
    VAR_KW,
    WHEN_KW,
    WHILE_KW,
]);

/// Keywords in some positions and names everywhere else.
pub const SOFT_KEYWORDS: TokenSet = TokenSet::new(&[
    BY_KW,
    CATCH_KW,
    CONSTRUCTOR_KW,
    CONTEXT_KW,
    DELEGATE_KW,
    DYNAMIC_KW,
    FIELD_KW,
    FILE_KW,
    FINALLY_KW,
    GET_KW,
    IMPORT_KW,
    INIT_KW,
    PARAM_KW,
    PROPERTY_KW,
    RECEIVER_KW,
    SET_KW,
    SETPARAM_KW,
    VALUE_KW,
    WHERE_KW,
]);

/// Keywords that modify declarations, and names everywhere else.
pub const MODIFIER_KEYWORDS: TokenSet = TokenSet::new(&[
    ABSTRACT_KW,
    ACTUAL_KW,
    ANNOTATION_KW,
    COMPANION_KW,
    CONST_KW,
    CROSSINLINE_KW,
    DATA_KW,
    ENUM_KW,
    EXPECT_KW,
    EXTERNAL_KW,
    FINAL_KW,
    INFIX_KW,
    INLINE_KW,
    INNER_KW,
    INTERNAL_KW,
    LATEINIT_KW,
    NOINLINE_KW,
    OPEN_KW,
    OPERATOR_KW,
    OUT_KW,
    OVERRIDE_KW,
    PRIVATE_KW,
    PROTECTED_KW,
    PUBLIC_KW,
    REIFIED_KW,
    SEALED_KW,
    SUSPEND_KW,
    TAILREC_KW,
    VARARG_KW,
    // `value class`
    VALUE_KW,
]);

/// The visibility modifiers.
pub const VISIBILITY: TokenSet = TokenSet::new(&[PUBLIC_KW, PRIVATE_KW, PROTECTED_KW, INTERNAL_KW]);

/// Every token kind that can be a name: identifiers, soft keywords and modifier keywords.
pub const NAME_TOKENS: TokenSet = SOFT_KEYWORDS.union(MODIFIER_KEYWORDS).union(TokenSet::new(&[IDENT]));

/// Literal tokens, the keywords `true`, `false` and `null` included, strings left out.
pub const LITERALS: TokenSet =
    TokenSet::new(&[INT_LITERAL, FLOAT_LITERAL, CHAR_LITERAL, TRUE_KW, FALSE_KW, NULL_KW]);

/// Assignment operators.
pub const ASSIGN_OPS: TokenSet = TokenSet::new(&[EQ, PLUS_EQ, MINUS_EQ, STAR_EQ, SLASH_EQ, PERCENT_EQ]);

/// The keyword spelled `word`, if any.
pub(crate) fn keyword(word: &[u8]) -> Option<SyntaxKind> {
    // Keywords are lowercase. Most identifiers fail on the first byte or on the length; the
    // others are compared with the few keywords of their first letter.
    let first = *word.first()?;
    if !first.is_ascii_lowercase() || !(2..=11).contains(&word.len()) {
        return None;
    }
    let candidates = KEYWORDS_BY_LETTER[usize::from(first - b'a')];
    candidates.iter().find(|(text, _)| *text == word).map(|&(_, kind)| kind)
}

type Keywords = &'static [(&'static [u8], SyntaxKind)];

/// Keywords by their first letter, `a` to `z`.
static KEYWORDS_BY_LETTER: [Keywords; 26] = [
    &[(b"as", AS_KW), (b"abstract", ABSTRACT_KW), (b"actual", ACTUAL_KW), (b"annotation", ANNOTATION_KW)],
    &[(b"break", BREAK_KW), (b"by", BY_KW)],
    &[
        (b"class", CLASS_KW),
        (b"continue", CONTINUE_KW),
        (b"catch", CATCH_KW),
        (b"constructor", CONSTRUCTOR_KW),
        (b"context", CONTEXT_KW),
        (b"companion", COMPANION_KW),
        (b"const", CONST_KW),
        (b"crossinline", CROSSINLINE_KW),
    ],
    &[(b"do", DO_KW), (b"delegate", DELEGATE_KW), (b"dynamic", DYNAMIC_KW), (b"data", DATA_KW)],
    &[(b"else", ELSE_KW), (b"enum", ENUM_KW), (b"expect", EXPECT_KW), (b"external", EXTERNAL_KW)],
    &[
        (b"false", FALSE_KW),
        (b"for", FOR_KW),
        (b"fun", FUN_KW),
        (b"field", FIELD_KW),
        (b"file", FILE_KW),
        (b"finally", FINALLY_KW),
        (b"final", FINAL_KW),
    ],
    &[(b"get", GET_KW)],
    &[],
    &[
        (b"if", IF_KW),
        (b"in", IN_KW),
        (b"interface", INTERFACE_KW),
        (b"is", IS_KW),
        (b"import", IMPORT_KW),
        (b"init", INIT_KW),
        (b"infix", INFIX_KW),
        (b"inline", INLINE_KW),
        (b"inner", INNER_KW),
        (b"internal", INTERNAL_KW),
    ],
    &[],
    &[],
    &[(b"lateinit", LATEINIT_KW)],
    &[],
    &[(b"null", NULL_KW), (b"noinline", NOINLINE_KW)],
    &[
        (b"object", OBJECT_KW),
        (b"open", OPEN_KW),
        (b"operator", OPERATOR_KW),
        (b"out", OUT_KW),
        (b"override", OVERRIDE_KW),
    ],
    &[
        (b"package", PACKAGE_KW),
        (b"param", PARAM_KW),
        (b"property", PROPERTY_KW),
        (b"private", PRIVATE_KW),
        (b"protected", PROTECTED_KW),
        (b"public", PUBLIC_KW),
    ],
    &[],
    &[(b"return", RETURN_KW), (b"receiver", RECEIVER_KW), (b"reified", REIFIED_KW)],
    &[
        (b"super", SUPER_KW),
        (b"set", SET_KW),
        (b"setparam", SETPARAM_KW),
        (b"sealed", SEALED_KW),
        (b"suspend", SUSPEND_KW),
    ],
    &[
        (b"this", THIS_KW),
        (b"throw", THROW_KW),
        (b"true", TRUE_KW),
        (b"try", TRY_KW),
        (b"typealias", TYPEALIAS_KW),
        (b"typeof", TYPEOF_KW),
        (b"tailrec", TAILREC_KW),
    ],
    &[],
    &[(b"val", VAL_KW), (b"var", VAR_KW), (b"value", VALUE_KW), (b"vararg", VARARG_KW)],
    &[(b"when", WHEN_KW), (b"while", WHILE_KW), (b"where", WHERE_KW)],
    &[],
    &[],
    &[],
];
