//! What the measures need to know about each language, by the names of its syntax kinds.
//!
//! The kinds are looked up by name once per language, into a table indexed by
//! the raw kind, so measuring a file costs one array access per node and token.

use std::sync::{Arc, Mutex};

use tx0_syntax::{Language, SyntaxKind};

/// A function that is measured on its own wherever it is.
pub(crate) const NAMED_FUNCTION: u32 = 1;
/// A function without a name of its own: measured on its own at the top level or when it is
/// given a name by its parent, otherwise counted in the function around it.
pub(crate) const ANONYMOUS_FUNCTION: u32 = 1 << 1;
/// A node that gives an anonymous function its name, such as `const f = () => ...`.
pub(crate) const NAMES_FUNCTION: u32 = 1 << 2;
/// A point where control flow branches.
pub(crate) const DECISION: u32 = 1 << 3;
/// A decision unless it is the default case: its first token is `default`, or `_` or `else`
/// in languages whose catch-all arm is written so.
pub(crate) const CASE: u32 = 1 << 4;
/// A node whose contents are one level deeper.
pub(crate) const NESTING: u32 = 1 << 5;
/// An `if`, for recognizing `else if`.
pub(crate) const IF: u32 = 1 << 6;
pub(crate) const PARAM_LIST: u32 = 1 << 7;
pub(crate) const PARAM: u32 = 1 << 8;
/// A parameter declaration that names several parameters, as Go's `a, b int`.
pub(crate) const PARAM_GROUP: u32 = 1 << 9;
/// A parameter written without a list, as in `x => x`.
pub(crate) const BARE_PARAM: u32 = 1 << 10;
/// Not searched for the parameter list: bodies, receivers and results.
pub(crate) const NOT_PARAMS: u32 = 1 << 11;
/// Left out of duplication: imports, package clauses, includes.
pub(crate) const NOT_DUPLICATED: u32 = 1 << 12;

/// Token flags.
pub(crate) const BOOLEAN_OPERATOR: u32 = 1 << 16;
pub(crate) const IDENTIFIER: u32 = 1 << 17;
pub(crate) const ELSE: u32 = 1 << 18;
/// Tokens that are left out of the token stream: layout tokens such as Python's indents.
pub(crate) const LAYOUT: u32 = 1 << 19;

/// The flags of every kind of a language.
#[derive(Debug)]
pub(crate) struct Table {
    flags: Vec<u32>,
}

impl Table {
    pub(crate) fn get(&self, kind: SyntaxKind) -> u32 {
        self.flags.get(usize::from(kind.raw())).copied().unwrap_or(0)
    }
}

struct Spec {
    named_functions: &'static [&'static str],
    anonymous_functions: &'static [&'static str],
    names_function: &'static [&'static str],
    decisions: &'static [&'static str],
    /// The kinds of `if`, and nodes that hold an `if` after `else`, for recognizing `else if`.
    ifs: &'static [&'static str],
    cases: &'static [&'static str],
    nesting: &'static [&'static str],
    param_lists: &'static [&'static str],
    params: &'static [&'static str],
    param_groups: &'static [&'static str],
    bare_params: &'static [&'static str],
    not_params: &'static [&'static str],
    not_duplicated: &'static [&'static str],
    boolean_operators: &'static [&'static str],
    identifiers: &'static [&'static str],
    layout: &'static [&'static str],
}

const GO: Spec = Spec {
    named_functions: &["FUNC_DECL"],
    anonymous_functions: &["FUNC_LIT"],
    names_function: &[],
    decisions: &["IF_STMT", "FOR_STMT", "CASE_CLAUSE", "COMM_CLAUSE"],
    ifs: &["IF_STMT"],
    cases: &["CASE_CLAUSE", "COMM_CLAUSE"],
    nesting: &["IF_STMT", "FOR_STMT", "CASE_CLAUSE", "COMM_CLAUSE"],
    param_lists: &["PARAM_LIST"],
    params: &["PARAM_DECL"],
    param_groups: &["PARAM_DECL"],
    bare_params: &[],
    not_params: &["BLOCK", "RECEIVER", "RESULT"],
    not_duplicated: &["PACKAGE_CLAUSE", "IMPORT_DECL"],
    boolean_operators: &["AMP_AMP", "PIPE_PIPE"],
    identifiers: &["IDENT"],
    layout: &[],
};

const PYTHON: Spec = Spec {
    named_functions: &["FUNCTION_DEF"],
    anonymous_functions: &["LAMBDA_EXPR"],
    names_function: &[],
    decisions: &[
        "IF_STMT",
        "ELIF_CLAUSE",
        "WHILE_STMT",
        "FOR_STMT",
        "EXCEPT_CLAUSE",
        "CASE_CLAUSE",
        "CONDITIONAL_EXPR",
        "COMP_FOR",
        "COMP_IF",
    ],
    ifs: &["IF_STMT"],
    cases: &[],
    nesting: &["IF_STMT", "WHILE_STMT", "FOR_STMT", "EXCEPT_CLAUSE", "CASE_CLAUSE", "CONDITIONAL_EXPR"],
    param_lists: &["PARAMETERS"],
    params: &["PARAM", "STAR_PARAM", "DOUBLE_STAR_PARAM"],
    param_groups: &[],
    bare_params: &[],
    not_params: &["BLOCK"],
    not_duplicated: &["IMPORT_STMT", "IMPORT_FROM_STMT"],
    boolean_operators: &["AND_KW", "OR_KW"],
    identifiers: &["IDENT"],
    layout: &["NEWLINE", "INDENT", "DEDENT"],
};

const JAVA: Spec = Spec {
    named_functions: &["METHOD_DECL", "CONSTRUCTOR_DECL", "COMPACT_CONSTRUCTOR_DECL"],
    anonymous_functions: &["LAMBDA_EXPR"],
    names_function: &[],
    decisions: &[
        "IF_STMT",
        "WHILE_STMT",
        "DO_STMT",
        "FOR_STMT",
        "FOREACH_STMT",
        "CATCH_CLAUSE",
        "CONDITIONAL_EXPR",
        "SWITCH_LABEL",
    ],
    ifs: &["IF_STMT"],
    cases: &["SWITCH_LABEL"],
    nesting: &[
        "IF_STMT",
        "WHILE_STMT",
        "DO_STMT",
        "FOR_STMT",
        "FOREACH_STMT",
        "CATCH_CLAUSE",
        "CONDITIONAL_EXPR",
        "SWITCH_GROUP",
        "SWITCH_RULE",
    ],
    param_lists: &["PARAM_LIST"],
    params: &["PARAM"],
    param_groups: &[],
    bare_params: &["PARAM"],
    not_params: &["BLOCK"],
    not_duplicated: &["PACKAGE_DECL", "IMPORT_DECL"],
    boolean_operators: &["AMP2", "PIPE2"],
    identifiers: &["IDENT"],
    layout: &[],
};

const TS: Spec = Spec {
    named_functions: &["FUNCTION_DECL", "METHOD", "CONSTRUCTOR", "GET_ACCESSOR", "SET_ACCESSOR"],
    anonymous_functions: &["FUNCTION_EXPR", "ARROW_FUNCTION"],
    names_function: &["DECLARATOR", "PROPERTY", "PROPERTY_DECL"],
    decisions: &[
        "IF_STMT",
        "WHILE_STMT",
        "DO_STMT",
        "FOR_STMT",
        "FOR_IN_STMT",
        "FOR_OF_STMT",
        "CASE_CLAUSE",
        "CATCH_CLAUSE",
        "CONDITIONAL_EXPR",
    ],
    ifs: &["IF_STMT"],
    cases: &[],
    nesting: &[
        "IF_STMT",
        "WHILE_STMT",
        "DO_STMT",
        "FOR_STMT",
        "FOR_IN_STMT",
        "FOR_OF_STMT",
        "CASE_CLAUSE",
        "DEFAULT_CLAUSE",
        "CATCH_CLAUSE",
        "CONDITIONAL_EXPR",
    ],
    param_lists: &["PARAM_LIST"],
    params: &["PARAM"],
    param_groups: &[],
    bare_params: &["NAME"],
    not_params: &["BLOCK"],
    not_duplicated: &["IMPORT_DECL"],
    boolean_operators: &["AMP2", "PIPE2", "QUESTION2"],
    identifiers: &["IDENT", "PRIVATE_NAME"],
    layout: &[],
};

const C: Spec = Spec {
    named_functions: &["FUNCTION_DEF"],
    anonymous_functions: &[],
    names_function: &[],
    decisions: &["IF_STMT", "WHILE_STMT", "DO_STMT", "FOR_STMT", "CASE_LABEL", "CONDITIONAL_EXPR"],
    ifs: &["IF_STMT"],
    cases: &[],
    nesting: &["IF_STMT", "WHILE_STMT", "DO_STMT", "FOR_STMT", "SWITCH_STMT", "CONDITIONAL_EXPR"],
    param_lists: &["PARAM_LIST"],
    params: &["PARAM"],
    param_groups: &[],
    bare_params: &[],
    not_params: &["COMPOUND_STMT"],
    not_duplicated: &["INCLUDE_DIRECTIVE"],
    boolean_operators: &["AMP2", "PIPE2"],
    identifiers: &["IDENT"],
    layout: &[],
};

const PHP: Spec = Spec {
    named_functions: &["FUNCTION_DECL", "METHOD_DECL"],
    anonymous_functions: &["CLOSURE", "ARROW_FN"],
    names_function: &[],
    decisions: &[
        "IF_STMT",
        "ELSEIF_CLAUSE",
        "WHILE_STMT",
        "DO_STMT",
        "FOR_STMT",
        "FOREACH_STMT",
        "CASE_CLAUSE",
        "MATCH_ARM",
        "CATCH_CLAUSE",
        "CONDITIONAL_EXPR",
    ],
    // An `else if` written in two words is an `if` inside the `else` clause.
    ifs: &["IF_STMT", "ELSE_CLAUSE"],
    cases: &["CASE_CLAUSE", "MATCH_ARM"],
    nesting: &[
        "IF_STMT",
        "WHILE_STMT",
        "DO_STMT",
        "FOR_STMT",
        "FOREACH_STMT",
        "CASE_CLAUSE",
        "MATCH_ARM",
        "CATCH_CLAUSE",
        "CONDITIONAL_EXPR",
    ],
    param_lists: &["PARAM_LIST"],
    params: &["PARAM"],
    param_groups: &[],
    bare_params: &[],
    not_params: &["BLOCK", "CLOSURE_USE", "RETURN_TYPE"],
    not_duplicated: &["USE_DECL"],
    boolean_operators: &["AMP2", "PIPE2", "AND_KW", "OR_KW", "QUESTION2"],
    identifiers: &["IDENT", "VAR_NAME"],
    layout: &[],
};

const RUST: Spec = Spec {
    named_functions: &["FN"],
    anonymous_functions: &["CLOSURE_EXPR"],
    names_function: &[],
    decisions: &["IF_EXPR", "WHILE_EXPR", "FOR_EXPR", "MATCH_ARM", "LET_ELSE"],
    ifs: &["IF_EXPR"],
    cases: &["MATCH_ARM"],
    nesting: &["IF_EXPR", "WHILE_EXPR", "FOR_EXPR", "LOOP_EXPR", "MATCH_ARM", "LET_ELSE"],
    param_lists: &["PARAM_LIST", "CLOSURE_PARAMS"],
    params: &["PARAM"],
    param_groups: &[],
    bare_params: &[],
    not_params: &["BLOCK", "RET_TYPE", "GENERIC_PARAMS", "WHERE_CLAUSE", "ATTR"],
    not_duplicated: &["USE"],
    boolean_operators: &["AMP2", "PIPE2"],
    identifiers: &["IDENT"],
    layout: &[],
};

const CSHARP: Spec = Spec {
    named_functions: &[
        "METHOD_DECL",
        "CONSTRUCTOR_DECL",
        "DESTRUCTOR_DECL",
        "OPERATOR_DECL",
        "CONVERSION_DECL",
        "LOCAL_FUNCTION",
    ],
    anonymous_functions: &["LAMBDA_EXPR", "ANONYMOUS_METHOD"],
    names_function: &[],
    decisions: &[
        "IF_STMT",
        "WHILE_STMT",
        "DO_STMT",
        "FOR_STMT",
        "FOREACH_STMT",
        "CASE_LABEL",
        "SWITCH_ARM",
        "CATCH_CLAUSE",
        "CONDITIONAL_EXPR",
    ],
    ifs: &["IF_STMT"],
    cases: &["SWITCH_ARM"],
    nesting: &[
        "IF_STMT",
        "WHILE_STMT",
        "DO_STMT",
        "FOR_STMT",
        "FOREACH_STMT",
        "SWITCH_SECTION",
        "SWITCH_ARM",
        "CATCH_CLAUSE",
        "CONDITIONAL_EXPR",
    ],
    param_lists: &["PARAM_LIST"],
    params: &["PARAM"],
    param_groups: &[],
    bare_params: &["PARAM"],
    not_params: &["BLOCK", "ARROW_BODY", "TYPE_PARAMS"],
    not_duplicated: &["USING_DIRECTIVE"],
    boolean_operators: &["AMP2", "PIPE2", "QUESTION2"],
    identifiers: &["IDENT"],
    layout: &[],
};

const KOTLIN: Spec = Spec {
    named_functions: &["FUN_DECL", "SECONDARY_CONSTRUCTOR"],
    anonymous_functions: &["LAMBDA_EXPR", "ANON_FUN"],
    names_function: &[],
    decisions: &["IF_EXPR", "WHILE_STMT", "DO_WHILE_STMT", "FOR_STMT", "WHEN_ENTRY", "CATCH_CLAUSE"],
    ifs: &["IF_EXPR"],
    cases: &["WHEN_ENTRY"],
    nesting: &["IF_EXPR", "WHILE_STMT", "DO_WHILE_STMT", "FOR_STMT", "WHEN_ENTRY", "CATCH_CLAUSE"],
    param_lists: &["PARAM_LIST", "LAMBDA_PARAMS"],
    params: &["PARAM"],
    param_groups: &[],
    bare_params: &[],
    not_params: &["BLOCK", "MODIFIERS", "TYPE_PARAMS", "RECEIVER_TYPE"],
    not_duplicated: &["PACKAGE_HEADER", "IMPORT_DIRECTIVE"],
    boolean_operators: &["AMP2", "PIPE2", "ELVIS"],
    identifiers: &["IDENT"],
    layout: &[],
};

/// Markup and style sheets have no functions or decisions; only lines and the token
/// stream for duplication are measured.
const MARKUP: Spec = Spec {
    named_functions: &[],
    anonymous_functions: &[],
    names_function: &[],
    decisions: &[],
    ifs: &[],
    cases: &[],
    nesting: &[],
    param_lists: &[],
    params: &[],
    param_groups: &[],
    bare_params: &[],
    not_params: &[],
    not_duplicated: &[],
    boolean_operators: &[],
    identifiers: &[],
    layout: &[],
};

fn spec(language: &Language) -> &'static Spec {
    match language.name {
        "html" | "css" | "scss" | "less" | "xml" => &MARKUP,
        "go" => &GO,
        "python" => &PYTHON,
        "java" => &JAVA,
        "c" => &C,
        "php" => &PHP,
        "rust" => &RUST,
        "csharp" => &CSHARP,
        "kotlin" => &KOTLIN,
        // Configuration languages have no functions and no branches: only lines count.
        "dockerfile" | "yaml" | "json" | "hcl" | "shell" | "text" => &DATA,
        // JavaScript, TypeScript and TSX share their kinds.
        _ => &TS,
    }
}

const DATA: Spec = Spec {
    named_functions: &[],
    anonymous_functions: &[],
    names_function: &[],
    decisions: &[],
    ifs: &[],
    cases: &[],
    nesting: &[],
    param_lists: &[],
    params: &[],
    param_groups: &[],
    bare_params: &[],
    not_params: &[],
    not_duplicated: &[],
    boolean_operators: &[],
    identifiers: &[],
    layout: &[],
};

fn build(language: &Language) -> Table {
    let spec = spec(language);
    let own = language.kind_names;
    let mut flags = vec![0; usize::from(SyntaxKind::FIRST_LANGUAGE) + own.len()];
    let groups: [(&[&str], u32); 15] = [
        (spec.named_functions, NAMED_FUNCTION),
        (spec.anonymous_functions, ANONYMOUS_FUNCTION),
        (spec.names_function, NAMES_FUNCTION),
        (spec.decisions, DECISION),
        (spec.cases, CASE),
        (spec.nesting, NESTING),
        (spec.ifs, IF),
        (spec.param_lists, PARAM_LIST),
        (spec.params, PARAM),
        (spec.param_groups, PARAM_GROUP),
        (spec.bare_params, BARE_PARAM),
        (spec.not_params, NOT_PARAMS),
        (spec.not_duplicated, NOT_DUPLICATED),
        (spec.boolean_operators, BOOLEAN_OPERATOR),
        (spec.identifiers, IDENTIFIER),
    ];
    for (index, name) in own.iter().enumerate() {
        let slot = &mut flags[usize::from(SyntaxKind::FIRST_LANGUAGE) + index];
        for (names, flag) in groups {
            if names.contains(name) {
                *slot |= flag;
            }
        }
        if *name == "ELSE_KW" {
            *slot |= ELSE;
        }
        if spec.layout.contains(name) {
            *slot |= LAYOUT;
        }
    }
    Table { flags }
}

static TABLES: Mutex<Vec<(usize, Arc<Table>)>> = Mutex::new(Vec::new());

/// The table of a language, built on first use. There is one per language.
pub(crate) fn table(language: &'static Language) -> Arc<Table> {
    let address = std::ptr::from_ref(language) as usize;
    let mut tables = TABLES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, table)) = tables.iter().find(|(a, _)| *a == address) {
        return Arc::clone(table);
    }
    let table = Arc::new(build(language));
    tables.push((address, Arc::clone(&table)));
    table
}
