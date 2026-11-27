//! Token, trivia and node kinds of JavaScript and TypeScript.
//!
//! Some conventions hold throughout:
//!
//! - Keywords have kinds of their own, including contextual ones such as `async`, `of` and
//!   `type`. Where a contextual keyword is used as a name, its token keeps the keyword kind;
//!   [`NAME_TOKENS`] lists every kind that can be a name.
//! - `<` and `>` are always single tokens. The operators `<=`, `<<`, `<<=`, `>=`, `>>`,
//!   `>>=`, `>>>` and `>>>=` are runs of adjacent `<`, `>` and `=` tokens with nothing
//!   between them, so that `>>` can also close two lists of type arguments.
//! - Declared names are `NAME` nodes; names used in expressions are `NAME_REF` nodes.
//!   Member names after `.`, property names and the names in type references are bare
//!   tokens. A computed property name is a `COMPUTED_NAME`.
//! - Modifiers (`export`, `default`, `declare`, `async`, `static`, `public`, `readonly`,
//!   ...) and decorators are the first children of the declaration they modify.
//! - Assignment targets such as `[a, b] = c` are expressions, as in the specification's
//!   cover grammar; binding patterns appear only where something is declared.
//! - A semicolon ends a statement only where one is written. Where automatic semicolon
//!   insertion applies, the statement just ends.
//!
//! Node shapes, informally:
//!
//! ```text
//! VAR_DECL        = Modifier* ('var' | 'let' | 'const' | 'using' | 'await' 'using') (DECLARATOR ','?)* ';'?
//! DECLARATOR      = Binding '!'? TYPE_ANNOTATION? ('=' Expr)?
//! Binding         = NAME | OBJECT_PATTERN | ARRAY_PATTERN
//! BINDING_ELEMENT = '...'? (PropertyName ':')? Binding ('=' Expr)?
//! IF_STMT         = 'if' '(' Expr ')' Stmt ('else' Stmt)?, where `else if` nests an IF_STMT
//! FOR_STMT        = 'for' '(' (VAR_DECL | Expr)? ';' Expr? ';' Expr? ')' Stmt
//! FOR_OF_STMT     = 'for' 'await'? '(' (VAR_DECL | Expr) 'of' Expr ')' Stmt, and FOR_IN_STMT alike
//! LABELED_STMT    = NAME ':' Stmt
//! CATCH_CLAUSE    = 'catch' ('(' DECLARATOR ')')? BLOCK
//! FUNCTION_DECL   = DECORATOR* Modifier* 'function' '*'? NAME? TYPE_PARAMS? PARAM_LIST TYPE_ANNOTATION? BLOCK? ';'?
//! PARAM           = DECORATOR* Modifier* '...'? Binding '?'? TYPE_ANNOTATION? ('=' Expr)?
//! CLASS_DECL      = DECORATOR* Modifier* 'class' NAME? TYPE_PARAMS? (EXTENDS_CLAUSE | IMPLEMENTS_CLAUSE)* CLASS_BODY
//! EXTENDS_CLAUSE  = 'extends' (HERITAGE_TYPE ','?)*, and IMPLEMENTS_CLAUSE alike
//! HERITAGE_TYPE   = Expr TYPE_ARGS?
//! STATIC_BLOCK    = 'static' BLOCK
//! INDEX_SIGNATURE = Modifier* '[' PARAM ']' TYPE_ANNOTATION? (',' | ';')?
//! PROPERTY_DECL   = DECORATOR* Modifier* PropertyName ('?' | '!')? TYPE_ANNOTATION? ('=' Expr)? ';'?
//! METHOD          = DECORATOR* Modifier* '*'? PropertyName '?'? TYPE_PARAMS? PARAM_LIST TYPE_ANNOTATION? BLOCK? ';'?
//! PropertyName    = IDENT | keyword | STRING | NUMBER | BIGINT | PRIVATE_NAME | COMPUTED_NAME
//! INTERFACE_DECL  = Modifier* 'interface' NAME TYPE_PARAMS? EXTENDS_CLAUSE? OBJECT_TYPE
//! ENUM_DECL       = Modifier* 'const'? 'enum' NAME '{' (ENUM_MEMBER ','?)* '}'
//! MODULE_DECL     = Modifier* ('namespace' | 'module' | 'global') (NAME ('.' NAME)* | STRING)? (MODULE_BLOCK | ';')?
//! IMPORT_DECL     = 'import' ('type' | 'defer')? (IMPORT_CLAUSE 'from')? STRING IMPORT_ATTRIBUTES? ';'?
//! IMPORT_CLAUSE   = NAME (',' (NAMESPACE_IMPORT | NAMED_IMPORTS))? | NAMESPACE_IMPORT | NAMED_IMPORTS
//! EXPORT_DECL     = 'export' 'type'? ('*' NAMESPACE_EXPORT? | NAMED_EXPORTS) ('from' STRING IMPORT_ATTRIBUTES?)? ';'?
//! EXPORT_ASSIGNMENT = 'export' ('=' | 'default') Expr ';'?
//! IMPORT_EQUALS_DECL = 'export'? 'import' 'type'? NAME '=' (EXTERNAL_MODULE_REF | ENTITY_NAME) ';'?
//! MEMBER_EXPR     = Expr ('.' | '?.') (IDENT | keyword | PRIVATE_NAME)
//! INDEX_EXPR      = Expr '?.'? '[' Expr ']'
//! CALL_EXPR       = Expr '?.'? TYPE_ARGS? ARG_LIST
//! IMPORT_CALL     = 'import' TYPE_ARGS? ARG_LIST?
//! NEW_EXPR        = 'new' Expr TYPE_ARGS? ARG_LIST?
//! AS_EXPR         = Expr 'as' Type, and SATISFIES_EXPR alike
//! TYPE_ASSERTION  = '<' Type '>' Expr
//! TEMPLATE_EXPR   = NO_SUBST_TEMPLATE | TEMPLATE_HEAD Expr (TEMPLATE_MIDDLE Expr)* TEMPLATE_TAIL
//! TAGGED_TEMPLATE_EXPR = Expr '?.'? TYPE_ARGS? TEMPLATE_EXPR
//! ARROW_FUNCTION  = 'async'? (NAME | TYPE_PARAMS? PARAM_LIST TYPE_ANNOTATION?) '=>' (BLOCK | Expr)
//! BINARY_EXPR     = Expr Operator Expr, where an operator may be several adjacent tokens
//! SEQUENCE_EXPR   = Expr (',' Expr)+
//! JSX_ELEMENT     = JSX_OPENING_ELEMENT JsxChild* JSX_CLOSING_ELEMENT
//! JSX_FRAGMENT    = JSX_OPENING_FRAGMENT JsxChild* JSX_CLOSING_FRAGMENT
//! JsxChild        = JSX_TEXT | JSX_EXPRESSION | JSX_ELEMENT | JSX_SELF_CLOSING_ELEMENT | JSX_FRAGMENT
//! JSX_OPENING_ELEMENT = '<' JsxName TYPE_ARGS? (JSX_ATTRIBUTE | JSX_SPREAD_ATTRIBUTE)* '>'
//! JSX_SELF_CLOSING_ELEMENT = '<' JsxName TYPE_ARGS? (JSX_ATTRIBUTE | JSX_SPREAD_ATTRIBUTE)* '/' '>'
//! JSX_ATTRIBUTE   = (IDENT | JSX_NAMESPACED_NAME) ('=' (STRING | JSX_EXPRESSION | JsxElement))?
//! JSX_EXPRESSION  = '{' '...'? Expr? '}'
//! JsxName         = IDENT | JSX_NAMESPACED_NAME | JSX_MEMBER_NAME
//! TYPE_REF        = IDENT ('.' IDENT)* TYPE_ARGS?, where any keyword can stand for an IDENT
//! TYPE_PARAM      = ('const' | 'in' | 'out')* NAME ('extends' Type)? ('=' Type)?
//! FUNCTION_TYPE   = TYPE_PARAMS? PARAM_LIST '=>' Type, and CONSTRUCTOR_TYPE after 'abstract'? 'new'
//! INFER_TYPE      = 'infer' TYPE_PARAM
//! MAPPED_TYPE     = '{' ('+' | '-')? 'readonly'? '[' TYPE_PARAM ('as' Type)? ']' ('+' | '-')? '?'? TYPE_ANNOTATION? ';'? '}'
//! TYPE_PREDICATE  = 'asserts'? (IDENT | THIS_TYPE) ('is' Type)?
//! OPTIONAL_TYPE   = Type '?', in a tuple an optional element, elsewhere a JSDoc nullable type
//! ```

use tx0_syntax::{SyntaxKind, TokenSet};

tx0_syntax::kinds! {
    names: KIND_NAMES, descriptions: KIND_DESCRIPTIONS;

    WHITESPACE: "whitespace",
    LINE_COMMENT: "comment",
    BLOCK_COMMENT: "comment",
    HASHBANG: "hashbang",

    IDENT: "identifier",
    PRIVATE_NAME: "private name",
    NUMBER: "number",
    BIGINT: "bigint literal",
    STRING: "string literal",
    REGEX: "regular expression",
    NO_SUBST_TEMPLATE: "template literal",
    TEMPLATE_HEAD: "template literal",
    TEMPLATE_MIDDLE: "template literal",
    TEMPLATE_TAIL: "template literal",
    JSX_TEXT: "JSX text",

    BREAK_KW: "`break`",
    CASE_KW: "`case`",
    CATCH_KW: "`catch`",
    CLASS_KW: "`class`",
    CONST_KW: "`const`",
    CONTINUE_KW: "`continue`",
    DEBUGGER_KW: "`debugger`",
    DEFAULT_KW: "`default`",
    DELETE_KW: "`delete`",
    DO_KW: "`do`",
    ELSE_KW: "`else`",
    ENUM_KW: "`enum`",
    EXPORT_KW: "`export`",
    EXTENDS_KW: "`extends`",
    FALSE_KW: "`false`",
    FINALLY_KW: "`finally`",
    FOR_KW: "`for`",
    FUNCTION_KW: "`function`",
    IF_KW: "`if`",
    IMPORT_KW: "`import`",
    IN_KW: "`in`",
    INSTANCEOF_KW: "`instanceof`",
    NEW_KW: "`new`",
    NULL_KW: "`null`",
    RETURN_KW: "`return`",
    SUPER_KW: "`super`",
    SWITCH_KW: "`switch`",
    THIS_KW: "`this`",
    THROW_KW: "`throw`",
    TRUE_KW: "`true`",
    TRY_KW: "`try`",
    TYPEOF_KW: "`typeof`",
    VAR_KW: "`var`",
    VOID_KW: "`void`",
    WHILE_KW: "`while`",
    WITH_KW: "`with`",

    ABSTRACT_KW: "`abstract`",
    ACCESSOR_KW: "`accessor`",
    AS_KW: "`as`",
    ASSERT_KW: "`assert`",
    ASSERTS_KW: "`asserts`",
    ASYNC_KW: "`async`",
    AWAIT_KW: "`await`",
    CONSTRUCTOR_KW: "`constructor`",
    DECLARE_KW: "`declare`",
    DEFER_KW: "`defer`",
    FROM_KW: "`from`",
    GET_KW: "`get`",
    GLOBAL_KW: "`global`",
    IMPLEMENTS_KW: "`implements`",
    INFER_KW: "`infer`",
    INTERFACE_KW: "`interface`",
    IS_KW: "`is`",
    KEYOF_KW: "`keyof`",
    LET_KW: "`let`",
    MODULE_KW: "`module`",
    NAMESPACE_KW: "`namespace`",
    OF_KW: "`of`",
    OUT_KW: "`out`",
    OVERRIDE_KW: "`override`",
    PACKAGE_KW: "`package`",
    PRIVATE_KW: "`private`",
    PROTECTED_KW: "`protected`",
    PUBLIC_KW: "`public`",
    READONLY_KW: "`readonly`",
    REQUIRE_KW: "`require`",
    SATISFIES_KW: "`satisfies`",
    SET_KW: "`set`",
    STATIC_KW: "`static`",
    TYPE_KW: "`type`",
    UNIQUE_KW: "`unique`",
    USING_KW: "`using`",
    YIELD_KW: "`yield`",

    L_BRACE: "`{`",
    R_BRACE: "`}`",
    L_PAREN: "`(`",
    R_PAREN: "`)`",
    L_BRACK: "`[`",
    R_BRACK: "`]`",
    DOT: "`.`",
    DOT3: "`...`",
    SEMICOLON: "`;`",
    COMMA: "`,`",
    LT: "`<`",
    GT: "`>`",
    EQ: "`=`",
    EQ2: "`==`",
    EQ3: "`===`",
    NEQ: "`!=`",
    NEQ2: "`!==`",
    ARROW: "`=>`",
    PLUS: "`+`",
    MINUS: "`-`",
    STAR: "`*`",
    STAR2: "`**`",
    SLASH: "`/`",
    PERCENT: "`%`",
    PLUS2: "`++`",
    MINUS2: "`--`",
    AMP: "`&`",
    PIPE: "`|`",
    CARET: "`^`",
    BANG: "`!`",
    TILDE: "`~`",
    AMP2: "`&&`",
    PIPE2: "`||`",
    QUESTION: "`?`",
    QUESTION2: "`??`",
    QUESTION_DOT: "`?.`",
    COLON: "`:`",
    AT: "`@`",
    PLUS_EQ: "`+=`",
    MINUS_EQ: "`-=`",
    STAR_EQ: "`*=`",
    STAR2_EQ: "`**=`",
    SLASH_EQ: "`/=`",
    PERCENT_EQ: "`%=`",
    AMP_EQ: "`&=`",
    PIPE_EQ: "`|=`",
    CARET_EQ: "`^=`",
    AMP2_EQ: "`&&=`",
    PIPE2_EQ: "`||=`",
    QUESTION2_EQ: "`??=`",

    SOURCE_FILE: "source file",

    BLOCK: "block",
    EMPTY_STMT: "empty statement",
    VAR_DECL: "variable declaration",
    DECLARATOR: "variable",
    EXPR_STMT: "expression statement",
    IF_STMT: "if statement",
    DO_STMT: "do statement",
    WHILE_STMT: "while statement",
    FOR_STMT: "for statement",
    FOR_IN_STMT: "for-in statement",
    FOR_OF_STMT: "for-of statement",
    CONTINUE_STMT: "continue statement",
    BREAK_STMT: "break statement",
    RETURN_STMT: "return statement",
    WITH_STMT: "with statement",
    SWITCH_STMT: "switch statement",
    CASE_CLAUSE: "case clause",
    DEFAULT_CLAUSE: "default clause",
    LABELED_STMT: "labeled statement",
    THROW_STMT: "throw statement",
    TRY_STMT: "try statement",
    CATCH_CLAUSE: "catch clause",
    FINALLY_CLAUSE: "finally clause",
    DEBUGGER_STMT: "debugger statement",

    FUNCTION_DECL: "function declaration",
    CLASS_DECL: "class declaration",
    INTERFACE_DECL: "interface declaration",
    TYPE_ALIAS_DECL: "type alias",
    ENUM_DECL: "enum declaration",
    ENUM_MEMBER: "enum member",
    MODULE_DECL: "namespace declaration",
    MODULE_BLOCK: "namespace body",
    IMPORT_DECL: "import declaration",
    IMPORT_CLAUSE: "import clause",
    NAMESPACE_IMPORT: "namespace import",
    NAMED_IMPORTS: "named imports",
    IMPORT_SPECIFIER: "import specifier",
    IMPORT_ATTRIBUTES: "import attributes",
    IMPORT_ATTRIBUTE: "import attribute",
    IMPORT_EQUALS_DECL: "import alias",
    EXTERNAL_MODULE_REF: "external module reference",
    ENTITY_NAME: "qualified name",
    EXPORT_DECL: "export declaration",
    NAMESPACE_EXPORT: "namespace export",
    NAMED_EXPORTS: "named exports",
    EXPORT_SPECIFIER: "export specifier",
    EXPORT_ASSIGNMENT: "export assignment",
    NAMESPACE_EXPORT_DECL: "global namespace export",

    DECORATOR: "decorator",
    PARAM_LIST: "parameters",
    PARAM: "parameter",
    TYPE_ANNOTATION: "type annotation",
    CLASS_BODY: "class body",
    EXTENDS_CLAUSE: "extends clause",
    IMPLEMENTS_CLAUSE: "implements clause",
    HERITAGE_TYPE: "base type",
    PROPERTY_DECL: "property declaration",
    METHOD: "method",
    CONSTRUCTOR: "constructor",
    GET_ACCESSOR: "getter",
    SET_ACCESSOR: "setter",
    INDEX_SIGNATURE: "index signature",
    STATIC_BLOCK: "static block",

    NAME: "name",
    OBJECT_PATTERN: "object pattern",
    ARRAY_PATTERN: "array pattern",
    BINDING_ELEMENT: "binding element",

    NAME_REF: "name",
    THIS_EXPR: "`this`",
    SUPER_EXPR: "`super`",
    LITERAL: "literal",
    ARRAY_EXPR: "array literal",
    OBJECT_EXPR: "object literal",
    PROPERTY: "property",
    SHORTHAND_PROPERTY: "shorthand property",
    COMPUTED_NAME: "computed property name",
    SPREAD_ELEMENT: "spread element",
    FUNCTION_EXPR: "function expression",
    ARROW_FUNCTION: "arrow function",
    CLASS_EXPR: "class expression",
    TEMPLATE_EXPR: "template literal",
    TAGGED_TEMPLATE_EXPR: "tagged template",
    PAREN_EXPR: "parenthesized expression",
    MEMBER_EXPR: "member access",
    INDEX_EXPR: "element access",
    CALL_EXPR: "call",
    ARG_LIST: "arguments",
    NEW_EXPR: "new expression",
    META_PROPERTY: "meta property",
    IMPORT_CALL: "dynamic import",
    NON_NULL_EXPR: "non-null assertion",
    AS_EXPR: "`as` expression",
    SATISFIES_EXPR: "`satisfies` expression",
    TYPE_ASSERTION: "type assertion",
    INSTANTIATION_EXPR: "instantiation expression",
    PREFIX_EXPR: "prefix expression",
    POSTFIX_EXPR: "postfix expression",
    AWAIT_EXPR: "await expression",
    YIELD_EXPR: "yield expression",
    BINARY_EXPR: "binary expression",
    ASSIGN_EXPR: "assignment",
    SEQUENCE_EXPR: "comma expression",
    CONDITIONAL_EXPR: "conditional expression",

    JSX_ELEMENT: "JSX element",
    JSX_SELF_CLOSING_ELEMENT: "JSX element",
    JSX_OPENING_ELEMENT: "JSX opening tag",
    JSX_CLOSING_ELEMENT: "JSX closing tag",
    JSX_FRAGMENT: "JSX fragment",
    JSX_OPENING_FRAGMENT: "JSX opening tag",
    JSX_CLOSING_FRAGMENT: "JSX closing tag",
    JSX_ATTRIBUTE: "JSX attribute",
    JSX_SPREAD_ATTRIBUTE: "JSX spread attribute",
    JSX_EXPRESSION: "JSX expression",
    JSX_NAMESPACED_NAME: "JSX namespaced name",
    JSX_MEMBER_NAME: "JSX member name",

    TYPE_PARAMS: "type parameters",
    TYPE_PARAM: "type parameter",
    TYPE_ARGS: "type arguments",
    TYPE_REF: "type reference",
    KEYWORD_TYPE: "keyword type",
    THIS_TYPE: "`this` type",
    LITERAL_TYPE: "literal type",
    ARRAY_TYPE: "array type",
    INDEXED_ACCESS_TYPE: "indexed access type",
    TUPLE_TYPE: "tuple type",
    NAMED_TUPLE_MEMBER: "named tuple member",
    OPTIONAL_TYPE: "optional type",
    REST_TYPE: "rest type",
    UNION_TYPE: "union type",
    INTERSECTION_TYPE: "intersection type",
    FUNCTION_TYPE: "function type",
    CONSTRUCTOR_TYPE: "constructor type",
    PAREN_TYPE: "parenthesized type",
    OBJECT_TYPE: "object type",
    MAPPED_TYPE: "mapped type",
    CONDITIONAL_TYPE: "conditional type",
    INFER_TYPE: "infer type",
    TYPE_OPERATOR: "type operator",
    TYPE_QUERY: "type query",
    IMPORT_TYPE: "import type",
    TEMPLATE_LITERAL_TYPE: "template literal type",
    TYPE_PREDICATE: "type predicate",
    JSDOC_TYPE: "JSDoc type",
    PROPERTY_SIGNATURE: "property signature",
    METHOD_SIGNATURE: "method signature",
    CALL_SIGNATURE: "call signature",
    CONSTRUCT_SIGNATURE: "construct signature",
}

/// Tokens whose text is part of the syntax fingerprint.
pub(crate) const TEXT_KINDS: TokenSet = TokenSet::new(&[
    IDENT,
    PRIVATE_NAME,
    NUMBER,
    BIGINT,
    STRING,
    REGEX,
    NO_SUBST_TEMPLATE,
    TEMPLATE_HEAD,
    TEMPLATE_MIDDLE,
    TEMPLATE_TAIL,
    JSX_TEXT,
    SyntaxKind::UNKNOWN,
]);

/// Keywords that are reserved words: they can never be the name of a variable.
pub const RESERVED_WORDS: TokenSet = TokenSet::new(&[
    BREAK_KW,
    CASE_KW,
    CATCH_KW,
    CLASS_KW,
    CONST_KW,
    CONTINUE_KW,
    DEBUGGER_KW,
    DEFAULT_KW,
    DELETE_KW,
    DO_KW,
    ELSE_KW,
    ENUM_KW,
    EXPORT_KW,
    EXTENDS_KW,
    FALSE_KW,
    FINALLY_KW,
    FOR_KW,
    FUNCTION_KW,
    IF_KW,
    IMPORT_KW,
    IN_KW,
    INSTANCEOF_KW,
    NEW_KW,
    NULL_KW,
    RETURN_KW,
    SUPER_KW,
    SWITCH_KW,
    THIS_KW,
    THROW_KW,
    TRUE_KW,
    TRY_KW,
    TYPEOF_KW,
    VAR_KW,
    VOID_KW,
    WHILE_KW,
    WITH_KW,
]);

/// Contextual keywords: keywords only in some positions, and names everywhere else.
pub const CONTEXTUAL_KEYWORDS: TokenSet = TokenSet::new(&[
    ABSTRACT_KW,
    ACCESSOR_KW,
    AS_KW,
    ASSERT_KW,
    ASSERTS_KW,
    ASYNC_KW,
    AWAIT_KW,
    CONSTRUCTOR_KW,
    DECLARE_KW,
    DEFER_KW,
    FROM_KW,
    GET_KW,
    GLOBAL_KW,
    IMPLEMENTS_KW,
    INFER_KW,
    INTERFACE_KW,
    IS_KW,
    KEYOF_KW,
    LET_KW,
    MODULE_KW,
    NAMESPACE_KW,
    OF_KW,
    OUT_KW,
    OVERRIDE_KW,
    PACKAGE_KW,
    PRIVATE_KW,
    PROTECTED_KW,
    PUBLIC_KW,
    READONLY_KW,
    REQUIRE_KW,
    SATISFIES_KW,
    SET_KW,
    STATIC_KW,
    TYPE_KW,
    UNIQUE_KW,
    USING_KW,
    YIELD_KW,
]);

/// Every token kind that can be the name of a variable: identifiers and contextual keywords.
pub const NAME_TOKENS: TokenSet = CONTEXTUAL_KEYWORDS.union(TokenSet::new(&[IDENT]));

/// Every keyword, reserved or contextual. After `.`, any of them is a member name.
pub const KEYWORDS: TokenSet = RESERVED_WORDS.union(CONTEXTUAL_KEYWORDS);

/// The keyword spelled `word`, if any.
pub(crate) fn keyword(word: &[u8]) -> Option<SyntaxKind> {
    // Keywords are lowercase; most identifiers fail this test or the one on the length.
    if !word.first().is_some_and(u8::is_ascii_lowercase) {
        return None;
    }
    if word.len() <= 5 { short_keyword(word) } else { long_keyword(word) }
}

fn short_keyword(word: &[u8]) -> Option<SyntaxKind> {
    Some(match word.len() {
        2 => match word {
            b"as" => AS_KW,
            b"do" => DO_KW,
            b"if" => IF_KW,
            b"in" => IN_KW,
            b"is" => IS_KW,
            b"of" => OF_KW,
            _ => return None,
        },
        3 => match word {
            b"for" => FOR_KW,
            b"get" => GET_KW,
            b"let" => LET_KW,
            b"new" => NEW_KW,
            b"out" => OUT_KW,
            b"set" => SET_KW,
            b"try" => TRY_KW,
            b"var" => VAR_KW,
            _ => return None,
        },
        4 => match word {
            b"case" => CASE_KW,
            b"else" => ELSE_KW,
            b"enum" => ENUM_KW,
            b"from" => FROM_KW,
            b"null" => NULL_KW,
            b"this" => THIS_KW,
            b"true" => TRUE_KW,
            b"type" => TYPE_KW,
            b"void" => VOID_KW,
            b"with" => WITH_KW,
            _ => return None,
        },
        5 => match word {
            b"async" => ASYNC_KW,
            b"await" => AWAIT_KW,
            b"break" => BREAK_KW,
            b"catch" => CATCH_KW,
            b"class" => CLASS_KW,
            b"const" => CONST_KW,
            b"defer" => DEFER_KW,
            b"false" => FALSE_KW,
            b"infer" => INFER_KW,
            b"keyof" => KEYOF_KW,
            b"super" => SUPER_KW,
            b"throw" => THROW_KW,
            b"using" => USING_KW,
            b"while" => WHILE_KW,
            b"yield" => YIELD_KW,
            _ => return None,
        },
        _ => return None,
    })
}

fn long_keyword(word: &[u8]) -> Option<SyntaxKind> {
    Some(match word.len() {
        6 => match word {
            b"assert" => ASSERT_KW,
            b"delete" => DELETE_KW,
            b"export" => EXPORT_KW,
            b"global" => GLOBAL_KW,
            b"import" => IMPORT_KW,
            b"module" => MODULE_KW,
            b"public" => PUBLIC_KW,
            b"return" => RETURN_KW,
            b"static" => STATIC_KW,
            b"switch" => SWITCH_KW,
            b"typeof" => TYPEOF_KW,
            b"unique" => UNIQUE_KW,
            _ => return None,
        },
        7 => match word {
            b"asserts" => ASSERTS_KW,
            b"declare" => DECLARE_KW,
            b"default" => DEFAULT_KW,
            b"extends" => EXTENDS_KW,
            b"finally" => FINALLY_KW,
            b"package" => PACKAGE_KW,
            b"private" => PRIVATE_KW,
            b"require" => REQUIRE_KW,
            _ => return None,
        },
        8 => match word {
            b"abstract" => ABSTRACT_KW,
            b"accessor" => ACCESSOR_KW,
            b"continue" => CONTINUE_KW,
            b"debugger" => DEBUGGER_KW,
            b"function" => FUNCTION_KW,
            b"override" => OVERRIDE_KW,
            b"readonly" => READONLY_KW,
            _ => return None,
        },
        9 => match word {
            b"interface" => INTERFACE_KW,
            b"namespace" => NAMESPACE_KW,
            b"protected" => PROTECTED_KW,
            b"satisfies" => SATISFIES_KW,
            _ => return None,
        },
        10 => match word {
            b"implements" => IMPLEMENTS_KW,
            b"instanceof" => INSTANCEOF_KW,
            _ => return None,
        },
        11 => match word {
            b"constructor" => CONSTRUCTOR_KW,
            _ => return None,
        },
        _ => return None,
    })
}
