//! Token, trivia and node kinds of C#.
//!
//! Some conventions hold throughout:
//!
//! - Reserved keywords have kinds of their own. Contextual keywords, such as `var`,
//!   `async`, `await`, `where`, `record`, `when` and the query keywords, are `IDENT`
//!   tokens, as they are names everywhere else; the parser recognizes them by their text,
//!   and the lexer records which contextual keyword a token spells (see
//!   [`contextual`]). A verbatim identifier such as `@class` is an `IDENT` that is never a
//!   keyword.
//! - `<` is a single token, and so are `<=`, `<<` and `<<=`. `>` is always a single token:
//!   the operators `>=`, `>>`, `>>=`, `>>>` and `>>>=` are runs of adjacent `>` and `=`
//!   tokens with nothing between them, so that `>>` can also close two lists of type
//!   arguments.
//! - Preprocessor directives are trivia, as in the C# compiler: a `DIRECTIVE` piece runs
//!   from the `#` to the end of its line. Text in branches of `#if` that the parser does
//!   not read is one `INACTIVE` piece per run of lines. A branch is not read when its
//!   condition is false, as in `#if false`, or when an earlier branch of the same group is
//!   read; symbols that the file does not `#define` or `#undef` are unknown, and a
//!   condition that depends on them counts as true. So of `#if NET ... #else ... #endif`
//!   the first branch is read.
//! - An interpolated string is a node of several tokens: its start (`$"`, `$@"`, `$"""`
//!   and so on), its text, its holes, each a `{` (`INTERP_OPEN`) with an expression and
//!   optional alignment and format before the matching `}` (`INTERP_CLOSE`), and its end.
//!   Other string literals, regular, verbatim and raw, are single `STRING_LITERAL` tokens.
//! - Declared names are `NAME` nodes; simple names used in expressions are `NAME_REF`
//!   nodes. Member names after `.`, `?.` and `->`, and the parts of names in types, are
//!   bare tokens.
//! - Attributes and modifiers before a declaration are grouped in a `MODIFIERS` node,
//!   which is left out when there are none.
//! - A simple name alone in a pattern may name a type or a constant; it is a
//!   `CONSTANT_PATTERN`. Patterns that can only be types, such as `int`, `List<T>` or
//!   `T[]`, are `TYPE_PATTERN`s.
//!
//! Node shapes, informally:
//!
//! ```text
//! COMPILATION_UNIT = (EXTERN_ALIAS | USING_DIRECTIVE | ATTRIBUTE_LIST | Member | GLOBAL_STMT | NAMESPACE_DECL | FILE_SCOPED_NAMESPACE_DECL)*
//! EXTERN_ALIAS     = 'extern' 'alias' NAME ';'
//! USING_DIRECTIVE  = 'global'? 'using' ('static' | 'unsafe')? (NAME '=')? Type ';'
//! NAMESPACE_DECL   = MODIFIERS? 'namespace' QUALIFIED_NAME NAMESPACE_BODY ';'?
//! NAMESPACE_BODY   = '{' (EXTERN_ALIAS | USING_DIRECTIVE | Member | NAMESPACE_DECL)* '}'
//! FILE_SCOPED_NAMESPACE_DECL = MODIFIERS? 'namespace' QUALIFIED_NAME ';' (EXTERN_ALIAS | USING_DIRECTIVE | Member)*, to the end of the file
//! QUALIFIED_NAME   = IDENT ('.' IDENT)*
//! GLOBAL_STMT      = Stmt, a top-level statement
//!
//! ATTRIBUTE_LIST   = '[' (IDENT ':')? ATTRIBUTE (',' ATTRIBUTE)* ','? ']', the target being any identifier or keyword
//! ATTRIBUTE        = NAMED_TYPE ATTRIBUTE_ARGS?
//! ATTRIBUTE_ARGS   = '(' (ATTRIBUTE_ARG (',' ATTRIBUTE_ARG)*)? ')'
//! ATTRIBUTE_ARG    = (IDENT ('=' | ':'))? Expr
//! MODIFIERS        = (ATTRIBUTE_LIST | 'public' | 'static' | 'partial' | 'async' | ...)+
//!
//! CLASS_DECL       = MODIFIERS? 'class' NAME TYPE_PARAMS? PARAM_LIST? BASE_LIST? CONSTRAINT_CLAUSE* (TYPE_BODY ';'? | ';')
//! STRUCT_DECL, INTERFACE_DECL alike, with 'struct' and 'interface'
//! RECORD_DECL      = MODIFIERS? 'record' ('class' | 'struct')? NAME TYPE_PARAMS? PARAM_LIST? BASE_LIST? CONSTRAINT_CLAUSE* (TYPE_BODY ';'? | ';')
//! ENUM_DECL        = MODIFIERS? 'enum' NAME BASE_LIST? ENUM_BODY ';'?
//! ENUM_BODY        = '{' (ENUM_MEMBER (',' ENUM_MEMBER)* ','?)? '}'
//! ENUM_MEMBER      = MODIFIERS? NAME ('=' Expr)?
//! DELEGATE_DECL    = MODIFIERS? 'delegate' Type NAME TYPE_PARAMS? PARAM_LIST CONSTRAINT_CLAUSE* ';'
//! EXTENSION_DECL   = MODIFIERS? 'extension' TYPE_PARAMS? PARAM_LIST CONSTRAINT_CLAUSE* TYPE_BODY
//! BASE_LIST        = ':' BASE_TYPE (',' BASE_TYPE)*
//! BASE_TYPE        = Type ARG_LIST?, with arguments for a primary constructor's base
//! TYPE_PARAMS      = '<' TYPE_PARAM (',' TYPE_PARAM)* '>'
//! TYPE_PARAM       = ATTRIBUTE_LIST* ('in' | 'out')? NAME
//! CONSTRAINT_CLAUSE = 'where' NAME ':' CONSTRAINT (',' CONSTRAINT)*
//! CONSTRAINT       = 'class' '?'? | 'struct' | 'default' | 'new' '(' ')' | 'allows' 'ref' 'struct' | Type
//! TYPE_BODY        = '{' Member* '}'
//!
//! FIELD_DECL       = MODIFIERS? Type VAR_DECLARATOR (',' VAR_DECLARATOR)* ';'
//! EVENT_FIELD_DECL = MODIFIERS? 'event' Type VAR_DECLARATOR (',' VAR_DECLARATOR)* ';'
//! VAR_DECLARATOR   = NAME BRACKETED_ARG_LIST? ('=' (Expr | INITIALIZER_EXPR))?
//! METHOD_DECL      = MODIFIERS? Type EXPLICIT_INTERFACE? NAME TYPE_PARAMS? PARAM_LIST CONSTRAINT_CLAUSE* Body
//! CONSTRUCTOR_DECL = MODIFIERS? NAME PARAM_LIST CTOR_INITIALIZER? Body
//! CTOR_INITIALIZER = ':' ('base' | 'this') ARG_LIST
//! DESTRUCTOR_DECL  = MODIFIERS? '~' NAME PARAM_LIST Body
//! OPERATOR_DECL    = MODIFIERS? Type EXPLICIT_INTERFACE? 'operator' 'checked'? Operator PARAM_LIST Body
//! CONVERSION_DECL  = MODIFIERS? ('implicit' | 'explicit') EXPLICIT_INTERFACE? 'operator' 'checked'? Type PARAM_LIST Body
//! Body             = BLOCK | ARROW_BODY ';' | ';'
//! PROPERTY_DECL    = MODIFIERS? Type EXPLICIT_INTERFACE? NAME (ACCESSOR_LIST ('=' (Expr | INITIALIZER_EXPR) ';')? | ARROW_BODY ';')
//! INDEXER_DECL     = MODIFIERS? Type EXPLICIT_INTERFACE? 'this' BRACKETED_PARAM_LIST (ACCESSOR_LIST | ARROW_BODY ';')
//! EVENT_DECL       = MODIFIERS? 'event' Type EXPLICIT_INTERFACE? NAME ACCESSOR_LIST
//! EXPLICIT_INTERFACE = NAMED_TYPE '.'
//! ACCESSOR_LIST    = '{' ACCESSOR* '}'
//! ACCESSOR         = MODIFIERS? ('get' | 'set' | 'init' | 'add' | 'remove') Body
//! ARROW_BODY       = '=>' Expr
//! PARAM_LIST       = '(' (PARAM (',' PARAM)*)? ')', and BRACKETED_PARAM_LIST with '[' ']'
//! PARAM            = MODIFIERS? Type NAME ('=' Expr)?, or a bare NAME in a lambda, or '__arglist'
//! NAME             = IDENT
//!
//! PREDEFINED_TYPE  = 'int' | 'string' | 'object' | 'void' | ...
//! NAMED_TYPE       = (IDENT '::')? IDENT TYPE_ARGS? ('.' IDENT TYPE_ARGS?)*
//! TYPE_ARGS        = '<' (Type? (',' Type?)*) '>', with types left out in `typeof(Dictionary<,>)`
//! NULLABLE_TYPE    = Type '?'
//! ARRAY_TYPE       = Type RANK_SPEC+
//! RANK_SPEC        = '[' ','* ']'
//! POINTER_TYPE     = Type '*'
//! TUPLE_TYPE       = '(' TUPLE_ELEMENT (',' TUPLE_ELEMENT)+ ')'
//! TUPLE_ELEMENT    = Type IDENT?
//! REF_TYPE         = 'ref' 'readonly'? Type
//! FUNCTION_POINTER_TYPE = 'delegate' '*' ('managed' | 'unmanaged' ('[' IDENT (',' IDENT)* ']')?)? '<' (('ref' | 'in' | 'out')? Type) (',' ...)* '>'
//!
//! BLOCK            = '{' Stmt* '}'
//! LOCAL_DECL       = ('await'? 'using')? MODIFIERS? Type VAR_DECLARATOR (',' VAR_DECLARATOR)* ';', without ';' in for, using and fixed
//! LOCAL_FUNCTION   = MODIFIERS? Type NAME TYPE_PARAMS? PARAM_LIST CONSTRAINT_CLAUSE* Body
//! EXPR_STMT        = Expr ';'
//! EMPTY_STMT       = ';'
//! LABELED_STMT     = NAME ':' Stmt
//! IF_STMT          = 'if' '(' Expr ')' Stmt ('else' Stmt)?, where `else if` nests an IF_STMT
//! WHILE_STMT       = 'while' '(' Expr ')' Stmt
//! DO_STMT          = 'do' Stmt 'while' '(' Expr ')' ';'
//! FOR_STMT         = 'for' '(' (LOCAL_DECL | FOR_INIT)? ';' Expr? ';' FOR_UPDATE? ')' Stmt
//! FOR_INIT         = Expr (',' Expr)*, and FOR_UPDATE alike
//! FOREACH_STMT     = 'await'? 'foreach' '(' (Type NAME | Expr) 'in' Expr ')' Stmt
//! SWITCH_STMT      = 'switch' Expr '{' SWITCH_SECTION* '}', where the expression is usually parenthesized
//! SWITCH_SECTION   = (CASE_LABEL | DEFAULT_LABEL)+ Stmt*
//! CASE_LABEL       = 'case' Pattern WHEN_CLAUSE? ':'
//! DEFAULT_LABEL    = 'default' ':'
//! WHEN_CLAUSE      = 'when' Expr
//! BREAK_STMT       = 'break' ';', and CONTINUE_STMT alike
//! GOTO_STMT        = 'goto' (IDENT | 'case' Expr | 'default') ';'
//! RETURN_STMT      = 'return' Expr? ';'
//! THROW_STMT       = 'throw' Expr? ';'
//! YIELD_STMT       = 'yield' ('return' Expr | 'break') ';'
//! TRY_STMT         = 'try' BLOCK CATCH_CLAUSE* FINALLY_CLAUSE?
//! CATCH_CLAUSE     = 'catch' CATCH_DECL? CATCH_FILTER? BLOCK
//! CATCH_DECL       = '(' Type NAME? ')'
//! CATCH_FILTER     = 'when' '(' Expr ')'
//! FINALLY_CLAUSE   = 'finally' BLOCK
//! CHECKED_STMT     = ('checked' | 'unchecked') BLOCK
//! UNSAFE_STMT      = 'unsafe' BLOCK
//! LOCK_STMT        = 'lock' '(' Expr ')' Stmt
//! USING_STMT       = 'await'? 'using' '(' (LOCAL_DECL | Expr) ')' Stmt
//! FIXED_STMT       = 'fixed' '(' LOCAL_DECL ')' Stmt
//!
//! LITERAL          = INT_LITERAL | REAL_LITERAL | CHAR_LITERAL | STRING_LITERAL | 'true' | 'false' | 'null' | 'default'
//! INTERPOLATED_STRING = INTERP_START (INTERP_TEXT | INTERPOLATION)* INTERP_END
//! INTERPOLATION    = INTERP_OPEN Expr (',' Expr)? (':' INTERP_FORMAT?)? INTERP_CLOSE
//! NAME_REF         = (IDENT '::')? IDENT TYPE_ARGS?
//! THIS_EXPR        = 'this', and BASE_EXPR alike
//! MEMBER_ACCESS    = Expr ('.' | '->') IDENT TYPE_ARGS?, or PREDEFINED_TYPE '.' IDENT
//! CONDITIONAL_ACCESS = Expr '?' '.' IDENT TYPE_ARGS?
//! ELEMENT_ACCESS   = Expr '?'? BRACKETED_ARG_LIST
//! INVOCATION_EXPR  = Expr ARG_LIST
//! ARG_LIST         = '(' (ARG (',' ARG)*)? ')', and BRACKETED_ARG_LIST with '[' ']'
//! ARG              = (IDENT ':')? ('ref' | 'out' | 'in')? (Expr | DECLARATION_EXPR)
//! PAREN_EXPR       = '(' Expr ')'
//! TUPLE_EXPR       = '(' ARG (',' ARG)+ ')'
//! CAST_EXPR        = '(' Type ')' Expr
//! OBJECT_CREATION  = 'new' Type ARG_LIST? INITIALIZER_EXPR?
//! IMPLICIT_OBJECT_CREATION = 'new' ARG_LIST INITIALIZER_EXPR?
//! ARRAY_CREATION   = 'new' Type BRACKETED_ARG_LIST? RANK_SPEC* INITIALIZER_EXPR?
//! IMPLICIT_ARRAY_CREATION = 'new' '[' ','* ']' INITIALIZER_EXPR
//! ANONYMOUS_OBJECT_CREATION = 'new' '{' (Expr (',' Expr)* ','?)? '}'
//! STACKALLOC_EXPR  = 'stackalloc' (Type BRACKETED_ARG_LIST? | '[' ']') INITIALIZER_EXPR?
//! INITIALIZER_EXPR = '{' ((Expr | INITIALIZER_EXPR) (',' (Expr | INITIALIZER_EXPR))* ','?)? '}'
//! IMPLICIT_ELEMENT_ACCESS = BRACKETED_ARG_LIST, the target of `[key] = value` in an initializer
//! COLLECTION_EXPR  = '[' ((Expr | SPREAD_ELEMENT) (',' (Expr | SPREAD_ELEMENT))* ','?)? ']'
//! SPREAD_ELEMENT   = '..' Expr
//! TYPEOF_EXPR      = 'typeof' '(' Type ')', and SIZEOF_EXPR and DEFAULT_EXPR alike
//! CHECKED_EXPR     = ('checked' | 'unchecked') '(' Expr ')'
//! LAMBDA_EXPR      = MODIFIERS? Type? (PARAM | PARAM_LIST) '=>' (BLOCK | Expr), with attributes, `async` and `static` in the modifiers
//! ANONYMOUS_METHOD = MODIFIERS? 'delegate' PARAM_LIST? BLOCK
//! PREFIX_EXPR      = ('+' | '-' | '!' | '~' | '++' | '--' | '&' | '*' | '^') Expr
//! POSTFIX_EXPR     = Expr ('++' | '--' | '!')
//! AWAIT_EXPR       = 'await' Expr
//! BINARY_EXPR      = Expr Operator Expr, where an operator may be several adjacent tokens
//! ASSIGN_EXPR      = Expr AssignOperator (Expr | INITIALIZER_EXPR)
//! CONDITIONAL_EXPR = Expr '?' Expr ':' Expr
//! IS_EXPR          = Expr 'is' Pattern
//! AS_EXPR          = Expr 'as' Type
//! RANGE_EXPR       = Expr? '..' Expr?
//! SWITCH_EXPR      = Expr 'switch' '{' (SWITCH_ARM (',' SWITCH_ARM)* ','?)? '}'
//! SWITCH_ARM       = Pattern WHEN_CLAUSE? '=>' Expr
//! WITH_EXPR        = Expr 'with' INITIALIZER_EXPR
//! THROW_EXPR       = 'throw' Expr
//! REF_EXPR         = 'ref' Expr
//! DECLARATION_EXPR = Type (NAME | PAREN_DESIGNATION)
//! PAREN_DESIGNATION = '(' (NAME | PAREN_DESIGNATION) (',' (NAME | PAREN_DESIGNATION))* ')'
//! QUERY_EXPR       = FROM_CLAUSE QueryClause* (SELECT_CLAUSE | GROUP_CLAUSE) QUERY_CONTINUATION?
//! QueryClause      = FROM_CLAUSE | LET_CLAUSE | WHERE_CLAUSE | JOIN_CLAUSE | ORDERBY_CLAUSE
//! FROM_CLAUSE      = 'from' Type? NAME 'in' Expr
//! LET_CLAUSE       = 'let' NAME '=' Expr
//! WHERE_CLAUSE     = 'where' Expr
//! JOIN_CLAUSE      = 'join' Type? NAME 'in' Expr 'on' Expr 'equals' Expr ('into' NAME)?
//! ORDERBY_CLAUSE   = 'orderby' ORDERING (',' ORDERING)*
//! ORDERING         = Expr ('ascending' | 'descending')?
//! SELECT_CLAUSE    = 'select' Expr
//! GROUP_CLAUSE     = 'group' Expr 'by' Expr
//! QUERY_CONTINUATION = 'into' NAME QueryClause* (SELECT_CLAUSE | GROUP_CLAUSE) QUERY_CONTINUATION?
//!
//! CONSTANT_PATTERN = Expr
//! TYPE_PATTERN     = Type
//! DECLARATION_PATTERN = Type (NAME | PAREN_DESIGNATION)
//! VAR_PATTERN      = 'var' (NAME | PAREN_DESIGNATION)
//! DISCARD_PATTERN  = '_'
//! RECURSIVE_PATTERN = Type? POSITIONAL_CLAUSE? PROPERTY_CLAUSE? NAME?
//! POSITIONAL_CLAUSE = '(' (SUBPATTERN (',' SUBPATTERN)*)? ')', and PROPERTY_CLAUSE with '{' '}' and a trailing ','
//! SUBPATTERN       = ((NAME_REF | MEMBER_ACCESS) ':')? Pattern
//! RELATIONAL_PATTERN = ('<' | '<=' | '>' | '>=') Expr
//! NOT_PATTERN      = 'not' Pattern
//! BINARY_PATTERN   = Pattern ('and' | 'or') Pattern
//! PAREN_PATTERN    = '(' Pattern ')'
//! LIST_PATTERN     = '[' ((Pattern | SLICE_PATTERN) (',' (Pattern | SLICE_PATTERN))* ','?)? ']' NAME?
//! SLICE_PATTERN    = '..' Pattern?
//! ```

use tx0_syntax::{SyntaxKind, TokenSet};

tx0_syntax::kinds! {
    names: KIND_NAMES, descriptions: KIND_DESCRIPTIONS;

    WHITESPACE: "whitespace",
    LINE_COMMENT: "comment",
    BLOCK_COMMENT: "comment",
    DOC_COMMENT: "documentation comment",
    DIRECTIVE: "preprocessor directive",
    INACTIVE: "inactive text",

    IDENT: "identifier",
    INT_LITERAL: "integer literal",
    REAL_LITERAL: "real literal",
    CHAR_LITERAL: "character literal",
    STRING_LITERAL: "string literal",
    INTERP_START: "start of an interpolated string",
    INTERP_TEXT: "text of an interpolated string",
    INTERP_OPEN: "`{`",
    INTERP_CLOSE: "`}`",
    INTERP_FORMAT: "format specifier",
    INTERP_END: "end of an interpolated string",

    ABSTRACT_KW: "`abstract`",
    AS_KW: "`as`",
    BASE_KW: "`base`",
    BOOL_KW: "`bool`",
    BREAK_KW: "`break`",
    BYTE_KW: "`byte`",
    CASE_KW: "`case`",
    CATCH_KW: "`catch`",
    CHAR_KW: "`char`",
    CHECKED_KW: "`checked`",
    CLASS_KW: "`class`",
    CONST_KW: "`const`",
    CONTINUE_KW: "`continue`",
    DECIMAL_KW: "`decimal`",
    DEFAULT_KW: "`default`",
    DELEGATE_KW: "`delegate`",
    DO_KW: "`do`",
    DOUBLE_KW: "`double`",
    ELSE_KW: "`else`",
    ENUM_KW: "`enum`",
    EVENT_KW: "`event`",
    EXPLICIT_KW: "`explicit`",
    EXTERN_KW: "`extern`",
    FALSE_KW: "`false`",
    FINALLY_KW: "`finally`",
    FIXED_KW: "`fixed`",
    FLOAT_KW: "`float`",
    FOR_KW: "`for`",
    FOREACH_KW: "`foreach`",
    GOTO_KW: "`goto`",
    IF_KW: "`if`",
    IMPLICIT_KW: "`implicit`",
    IN_KW: "`in`",
    INT_KW: "`int`",
    INTERFACE_KW: "`interface`",
    INTERNAL_KW: "`internal`",
    IS_KW: "`is`",
    LOCK_KW: "`lock`",
    LONG_KW: "`long`",
    NAMESPACE_KW: "`namespace`",
    NEW_KW: "`new`",
    NULL_KW: "`null`",
    OBJECT_KW: "`object`",
    OPERATOR_KW: "`operator`",
    OUT_KW: "`out`",
    OVERRIDE_KW: "`override`",
    PARAMS_KW: "`params`",
    PRIVATE_KW: "`private`",
    PROTECTED_KW: "`protected`",
    PUBLIC_KW: "`public`",
    READONLY_KW: "`readonly`",
    REF_KW: "`ref`",
    RETURN_KW: "`return`",
    SBYTE_KW: "`sbyte`",
    SEALED_KW: "`sealed`",
    SHORT_KW: "`short`",
    SIZEOF_KW: "`sizeof`",
    STACKALLOC_KW: "`stackalloc`",
    STATIC_KW: "`static`",
    STRING_KW: "`string`",
    STRUCT_KW: "`struct`",
    SWITCH_KW: "`switch`",
    THIS_KW: "`this`",
    THROW_KW: "`throw`",
    TRUE_KW: "`true`",
    TRY_KW: "`try`",
    TYPEOF_KW: "`typeof`",
    UINT_KW: "`uint`",
    ULONG_KW: "`ulong`",
    UNCHECKED_KW: "`unchecked`",
    UNSAFE_KW: "`unsafe`",
    USHORT_KW: "`ushort`",
    USING_KW: "`using`",
    VIRTUAL_KW: "`virtual`",
    VOID_KW: "`void`",
    VOLATILE_KW: "`volatile`",
    WHILE_KW: "`while`",

    L_PAREN: "`(`",
    R_PAREN: "`)`",
    L_BRACE: "`{`",
    R_BRACE: "`}`",
    L_BRACK: "`[`",
    R_BRACK: "`]`",
    SEMICOLON: "`;`",
    COMMA: "`,`",
    DOT: "`.`",
    DOT2: "`..`",
    COLON: "`:`",
    COLON2: "`::`",
    QUESTION: "`?`",
    QUESTION2: "`??`",
    QUESTION2_EQ: "`??=`",
    EQ: "`=`",
    EQ2: "`==`",
    NEQ: "`!=`",
    LT: "`<`",
    LT_EQ: "`<=`",
    LT2: "`<<`",
    LT2_EQ: "`<<=`",
    GT: "`>`",
    BANG: "`!`",
    TILDE: "`~`",
    PLUS: "`+`",
    MINUS: "`-`",
    STAR: "`*`",
    SLASH: "`/`",
    PERCENT: "`%`",
    AMP: "`&`",
    PIPE: "`|`",
    CARET: "`^`",
    AMP2: "`&&`",
    PIPE2: "`||`",
    PLUS2: "`++`",
    MINUS2: "`--`",
    PLUS_EQ: "`+=`",
    MINUS_EQ: "`-=`",
    STAR_EQ: "`*=`",
    SLASH_EQ: "`/=`",
    PERCENT_EQ: "`%=`",
    AMP_EQ: "`&=`",
    PIPE_EQ: "`|=`",
    CARET_EQ: "`^=`",
    FAT_ARROW: "`=>`",
    ARROW: "`->`",

    COMPILATION_UNIT: "compilation unit",
    EXTERN_ALIAS: "extern alias",
    USING_DIRECTIVE: "using directive",
    NAMESPACE_DECL: "namespace declaration",
    NAMESPACE_BODY: "namespace body",
    FILE_SCOPED_NAMESPACE_DECL: "file-scoped namespace declaration",
    QUALIFIED_NAME: "qualified name",
    GLOBAL_STMT: "top-level statement",

    ATTRIBUTE_LIST: "attribute list",
    ATTRIBUTE: "attribute",
    ATTRIBUTE_ARGS: "attribute arguments",
    ATTRIBUTE_ARG: "attribute argument",
    MODIFIERS: "modifiers",

    CLASS_DECL: "class declaration",
    STRUCT_DECL: "struct declaration",
    INTERFACE_DECL: "interface declaration",
    RECORD_DECL: "record declaration",
    ENUM_DECL: "enum declaration",
    ENUM_BODY: "enum body",
    ENUM_MEMBER: "enum member",
    DELEGATE_DECL: "delegate declaration",
    EXTENSION_DECL: "extension block",
    BASE_LIST: "base list",
    BASE_TYPE: "base type",
    TYPE_PARAMS: "type parameters",
    TYPE_PARAM: "type parameter",
    CONSTRAINT_CLAUSE: "constraint clause",
    CONSTRAINT: "constraint",
    TYPE_BODY: "type body",

    FIELD_DECL: "field declaration",
    EVENT_FIELD_DECL: "event field declaration",
    VAR_DECLARATOR: "variable",
    METHOD_DECL: "method declaration",
    CONSTRUCTOR_DECL: "constructor declaration",
    CTOR_INITIALIZER: "constructor initializer",
    DESTRUCTOR_DECL: "finalizer declaration",
    OPERATOR_DECL: "operator declaration",
    CONVERSION_DECL: "conversion operator declaration",
    PROPERTY_DECL: "property declaration",
    INDEXER_DECL: "indexer declaration",
    EVENT_DECL: "event declaration",
    EXPLICIT_INTERFACE: "explicit interface",
    ACCESSOR_LIST: "accessors",
    ACCESSOR: "accessor",
    ARROW_BODY: "expression body",
    PARAM_LIST: "parameters",
    BRACKETED_PARAM_LIST: "parameters",
    PARAM: "parameter",
    NAME: "name",

    PREDEFINED_TYPE: "predefined type",
    NAMED_TYPE: "named type",
    TYPE_ARGS: "type arguments",
    NULLABLE_TYPE: "nullable type",
    ARRAY_TYPE: "array type",
    RANK_SPEC: "array rank",
    POINTER_TYPE: "pointer type",
    TUPLE_TYPE: "tuple type",
    TUPLE_ELEMENT: "tuple element",
    REF_TYPE: "ref type",
    FUNCTION_POINTER_TYPE: "function pointer type",

    BLOCK: "block",
    LOCAL_DECL: "local variable declaration",
    LOCAL_FUNCTION: "local function",
    EXPR_STMT: "expression statement",
    EMPTY_STMT: "empty statement",
    LABELED_STMT: "labeled statement",
    IF_STMT: "if statement",
    WHILE_STMT: "while statement",
    DO_STMT: "do statement",
    FOR_STMT: "for statement",
    FOR_INIT: "for initializer",
    FOR_UPDATE: "for update",
    FOREACH_STMT: "foreach statement",
    SWITCH_STMT: "switch statement",
    SWITCH_SECTION: "switch section",
    CASE_LABEL: "case label",
    DEFAULT_LABEL: "default label",
    WHEN_CLAUSE: "when clause",
    BREAK_STMT: "break statement",
    CONTINUE_STMT: "continue statement",
    GOTO_STMT: "goto statement",
    RETURN_STMT: "return statement",
    THROW_STMT: "throw statement",
    YIELD_STMT: "yield statement",
    TRY_STMT: "try statement",
    CATCH_CLAUSE: "catch clause",
    CATCH_DECL: "catch declaration",
    CATCH_FILTER: "catch filter",
    FINALLY_CLAUSE: "finally clause",
    CHECKED_STMT: "checked statement",
    UNSAFE_STMT: "unsafe statement",
    LOCK_STMT: "lock statement",
    USING_STMT: "using statement",
    FIXED_STMT: "fixed statement",

    LITERAL: "literal",
    INTERPOLATED_STRING: "interpolated string",
    INTERPOLATION: "interpolation",
    NAME_REF: "name",
    THIS_EXPR: "`this`",
    BASE_EXPR: "`base`",
    MEMBER_ACCESS: "member access",
    CONDITIONAL_ACCESS: "conditional access",
    ELEMENT_ACCESS: "element access",
    INVOCATION_EXPR: "invocation",
    ARG_LIST: "arguments",
    BRACKETED_ARG_LIST: "arguments",
    ARG: "argument",
    PAREN_EXPR: "parenthesized expression",
    TUPLE_EXPR: "tuple",
    CAST_EXPR: "cast",
    OBJECT_CREATION: "object creation",
    IMPLICIT_OBJECT_CREATION: "object creation",
    ARRAY_CREATION: "array creation",
    IMPLICIT_ARRAY_CREATION: "array creation",
    ANONYMOUS_OBJECT_CREATION: "anonymous object creation",
    STACKALLOC_EXPR: "stackalloc expression",
    INITIALIZER_EXPR: "initializer",
    IMPLICIT_ELEMENT_ACCESS: "element initializer target",
    COLLECTION_EXPR: "collection expression",
    SPREAD_ELEMENT: "spread element",
    TYPEOF_EXPR: "typeof expression",
    SIZEOF_EXPR: "sizeof expression",
    DEFAULT_EXPR: "default expression",
    CHECKED_EXPR: "checked expression",
    LAMBDA_EXPR: "lambda expression",
    ANONYMOUS_METHOD: "anonymous method",
    PREFIX_EXPR: "prefix expression",
    POSTFIX_EXPR: "postfix expression",
    AWAIT_EXPR: "await expression",
    BINARY_EXPR: "binary expression",
    ASSIGN_EXPR: "assignment",
    CONDITIONAL_EXPR: "conditional expression",
    IS_EXPR: "is expression",
    AS_EXPR: "as expression",
    RANGE_EXPR: "range expression",
    SWITCH_EXPR: "switch expression",
    SWITCH_ARM: "switch expression arm",
    WITH_EXPR: "with expression",
    THROW_EXPR: "throw expression",
    REF_EXPR: "ref expression",
    DECLARATION_EXPR: "declaration expression",
    PAREN_DESIGNATION: "parenthesized designation",
    QUERY_EXPR: "query expression",
    FROM_CLAUSE: "from clause",
    LET_CLAUSE: "let clause",
    WHERE_CLAUSE: "where clause",
    JOIN_CLAUSE: "join clause",
    ORDERBY_CLAUSE: "orderby clause",
    ORDERING: "ordering",
    SELECT_CLAUSE: "select clause",
    GROUP_CLAUSE: "group clause",
    QUERY_CONTINUATION: "query continuation",

    CONSTANT_PATTERN: "constant pattern",
    TYPE_PATTERN: "type pattern",
    DECLARATION_PATTERN: "declaration pattern",
    VAR_PATTERN: "var pattern",
    DISCARD_PATTERN: "discard pattern",
    RECURSIVE_PATTERN: "recursive pattern",
    POSITIONAL_CLAUSE: "positional pattern",
    PROPERTY_CLAUSE: "property pattern",
    SUBPATTERN: "subpattern",
    RELATIONAL_PATTERN: "relational pattern",
    NOT_PATTERN: "not pattern",
    BINARY_PATTERN: "binary pattern",
    PAREN_PATTERN: "parenthesized pattern",
    LIST_PATTERN: "list pattern",
    SLICE_PATTERN: "slice pattern",
}

/// Tokens whose text is part of the syntax fingerprint.
pub(crate) const TEXT_KINDS: TokenSet = TokenSet::new(&[
    IDENT,
    INT_LITERAL,
    REAL_LITERAL,
    CHAR_LITERAL,
    STRING_LITERAL,
    INTERP_START,
    INTERP_TEXT,
    INTERP_OPEN,
    INTERP_CLOSE,
    INTERP_FORMAT,
    INTERP_END,
    SyntaxKind::UNKNOWN,
]);

/// The predefined types, and `void`.
pub const PREDEFINED_TYPES: TokenSet = TokenSet::new(&[
    BOOL_KW, BYTE_KW, CHAR_KW, DECIMAL_KW, DOUBLE_KW, FLOAT_KW, INT_KW, LONG_KW, OBJECT_KW, SBYTE_KW,
    SHORT_KW, STRING_KW, UINT_KW, ULONG_KW, USHORT_KW, VOID_KW,
]);

/// Literal tokens, the keywords `true`, `false` and `null` included.
pub const LITERALS: TokenSet =
    TokenSet::new(&[INT_LITERAL, REAL_LITERAL, CHAR_LITERAL, STRING_LITERAL, TRUE_KW, FALSE_KW, NULL_KW]);

/// Keywords that are modifiers of declarations.
pub const MODIFIER_KEYWORDS: TokenSet = TokenSet::new(&[
    PUBLIC_KW,
    PRIVATE_KW,
    PROTECTED_KW,
    INTERNAL_KW,
    STATIC_KW,
    READONLY_KW,
    CONST_KW,
    VOLATILE_KW,
    VIRTUAL_KW,
    OVERRIDE_KW,
    ABSTRACT_KW,
    SEALED_KW,
    EXTERN_KW,
    UNSAFE_KW,
    NEW_KW,
    FIXED_KW,
]);

/// Contextual keywords, as recorded by the lexer for `IDENT` tokens. Zero means none.
pub mod contextual {
    pub const ADD: u8 = 1;
    pub const ALIAS: u8 = 2;
    pub const ALLOWS: u8 = 3;
    pub const AND: u8 = 4;
    pub const ASCENDING: u8 = 5;
    pub const ASYNC: u8 = 6;
    pub const AWAIT: u8 = 7;
    pub const BY: u8 = 8;
    pub const DESCENDING: u8 = 9;
    pub const EQUALS: u8 = 10;
    pub const FILE: u8 = 11;
    pub const FROM: u8 = 12;
    pub const GET: u8 = 13;
    pub const GLOBAL: u8 = 14;
    pub const GROUP: u8 = 15;
    pub const INIT: u8 = 16;
    pub const INTO: u8 = 17;
    pub const JOIN: u8 = 18;
    pub const LET: u8 = 19;
    pub const MANAGED: u8 = 20;
    pub const NOT: u8 = 21;
    pub const ON: u8 = 22;
    pub const OR: u8 = 23;
    pub const ORDERBY: u8 = 24;
    pub const PARTIAL: u8 = 25;
    pub const RECORD: u8 = 26;
    pub const REMOVE: u8 = 27;
    pub const REQUIRED: u8 = 28;
    pub const SCOPED: u8 = 29;
    pub const SELECT: u8 = 30;
    pub const SET: u8 = 31;
    pub const UNMANAGED: u8 = 32;
    pub const VAR: u8 = 33;
    pub const WHEN: u8 = 34;
    pub const WHERE: u8 = 35;
    pub const WITH: u8 = 36;
    pub const YIELD: u8 = 37;
    pub const UNDERSCORE: u8 = 38;
    pub const ARGLIST: u8 = 39;
    pub const EXTENSION: u8 = 40;
    pub const NAMEOF: u8 = 41;
    pub const ASSEMBLY: u8 = 42;
    pub const MODULE: u8 = 43;
}

/// The contextual keyword spelled `word`, or zero.
pub(crate) fn contextual_keyword(word: &[u8]) -> u8 {
    use contextual::*;
    match word {
        b"add" => ADD,
        b"alias" => ALIAS,
        b"allows" => ALLOWS,
        b"and" => AND,
        b"ascending" => ASCENDING,
        b"async" => ASYNC,
        b"await" => AWAIT,
        b"by" => BY,
        b"descending" => DESCENDING,
        b"equals" => EQUALS,
        b"file" => FILE,
        b"from" => FROM,
        b"get" => GET,
        b"global" => GLOBAL,
        b"group" => GROUP,
        b"init" => INIT,
        b"into" => INTO,
        b"join" => JOIN,
        b"let" => LET,
        b"managed" => MANAGED,
        b"not" => NOT,
        b"on" => ON,
        b"or" => OR,
        b"orderby" => ORDERBY,
        b"partial" => PARTIAL,
        b"record" => RECORD,
        b"remove" => REMOVE,
        b"required" => REQUIRED,
        b"scoped" => SCOPED,
        b"select" => SELECT,
        b"set" => SET,
        b"unmanaged" => UNMANAGED,
        b"var" => VAR,
        b"when" => WHEN,
        b"where" => WHERE,
        b"with" => WITH,
        b"yield" => YIELD,
        b"_" => UNDERSCORE,
        b"__arglist" => ARGLIST,
        b"extension" => EXTENSION,
        b"nameof" => NAMEOF,
        b"assembly" => ASSEMBLY,
        b"module" => MODULE,
        _ => 0,
    }
}

/// The reserved keyword spelled `word`, if any.
pub(crate) fn keyword(word: &[u8]) -> Option<SyntaxKind> {
    // Keywords are lowercase. Most identifiers fail on the first byte or the length; the
    // others are compared with the few keywords of their first letter.
    let first = *word.first()?;
    if !first.is_ascii_lowercase() || !(2..=10).contains(&word.len()) {
        return None;
    }
    let candidates = KEYWORDS_BY_LETTER[usize::from(first - b'a')];
    candidates.iter().find(|(text, _)| *text == word).map(|&(_, kind)| kind)
}

type Keywords = &'static [(&'static [u8], SyntaxKind)];

/// Keywords by their first letter, `a` to `z`.
static KEYWORDS_BY_LETTER: [Keywords; 26] = [
    &[(b"abstract", ABSTRACT_KW), (b"as", AS_KW)],
    &[(b"base", BASE_KW), (b"bool", BOOL_KW), (b"break", BREAK_KW), (b"byte", BYTE_KW)],
    &[
        (b"case", CASE_KW),
        (b"catch", CATCH_KW),
        (b"char", CHAR_KW),
        (b"checked", CHECKED_KW),
        (b"class", CLASS_KW),
        (b"const", CONST_KW),
        (b"continue", CONTINUE_KW),
    ],
    &[
        (b"decimal", DECIMAL_KW),
        (b"default", DEFAULT_KW),
        (b"delegate", DELEGATE_KW),
        (b"do", DO_KW),
        (b"double", DOUBLE_KW),
    ],
    &[
        (b"else", ELSE_KW),
        (b"enum", ENUM_KW),
        (b"event", EVENT_KW),
        (b"explicit", EXPLICIT_KW),
        (b"extern", EXTERN_KW),
    ],
    &[
        (b"false", FALSE_KW),
        (b"finally", FINALLY_KW),
        (b"fixed", FIXED_KW),
        (b"float", FLOAT_KW),
        (b"for", FOR_KW),
        (b"foreach", FOREACH_KW),
    ],
    &[(b"goto", GOTO_KW)],
    &[],
    &[
        (b"if", IF_KW),
        (b"implicit", IMPLICIT_KW),
        (b"in", IN_KW),
        (b"int", INT_KW),
        (b"interface", INTERFACE_KW),
        (b"internal", INTERNAL_KW),
        (b"is", IS_KW),
    ],
    &[],
    &[],
    &[(b"lock", LOCK_KW), (b"long", LONG_KW)],
    &[],
    &[(b"namespace", NAMESPACE_KW), (b"new", NEW_KW), (b"null", NULL_KW)],
    &[(b"object", OBJECT_KW), (b"operator", OPERATOR_KW), (b"out", OUT_KW), (b"override", OVERRIDE_KW)],
    &[(b"params", PARAMS_KW), (b"private", PRIVATE_KW), (b"protected", PROTECTED_KW), (b"public", PUBLIC_KW)],
    &[],
    &[(b"readonly", READONLY_KW), (b"ref", REF_KW), (b"return", RETURN_KW)],
    &[
        (b"sbyte", SBYTE_KW),
        (b"sealed", SEALED_KW),
        (b"short", SHORT_KW),
        (b"sizeof", SIZEOF_KW),
        (b"stackalloc", STACKALLOC_KW),
        (b"static", STATIC_KW),
        (b"string", STRING_KW),
        (b"struct", STRUCT_KW),
        (b"switch", SWITCH_KW),
    ],
    &[(b"this", THIS_KW), (b"throw", THROW_KW), (b"true", TRUE_KW), (b"try", TRY_KW), (b"typeof", TYPEOF_KW)],
    &[
        (b"uint", UINT_KW),
        (b"ulong", ULONG_KW),
        (b"unchecked", UNCHECKED_KW),
        (b"unsafe", UNSAFE_KW),
        (b"ushort", USHORT_KW),
        (b"using", USING_KW),
    ],
    &[(b"virtual", VIRTUAL_KW), (b"void", VOID_KW), (b"volatile", VOLATILE_KW)],
    &[(b"while", WHILE_KW)],
    &[],
    &[],
    &[],
];
