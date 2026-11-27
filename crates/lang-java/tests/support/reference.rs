//! The Java compiler's parser as a reference, run through the source launcher of the JDK
//! by `tests/reference/Oracle.java`. Tests that use it skip when `java` or the module
//! `jdk.compiler` is not available; `TX0_JAVA` names the `java` command if it is not on the
//! path.
//!
//! Besides accepting or rejecting a file, the compiler reports the shape of its tree:
//! declarations, statements, expressions and patterns in preorder, by kind, with names,
//! types, modifiers and annotations left out. [`shape`] projects our trees the same way,
//! so that the two can be compared.

use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use tx0_java::kind::*;
use tx0_syntax::{SyntaxKind, SyntaxNode, SyntaxTree};

/// What the reference parser said about one file.
#[derive(Clone, Debug)]
pub(crate) struct Verdict {
    pub(crate) rejected: bool,
    /// The first syntax error, if any.
    pub(crate) message: String,
    /// The shape of the compiler's tree, or with `hashed` its hash, see [`shape_hash`].
    pub(crate) shape: String,
}

/// The reference verdicts for `paths`, in order, or why they are not available. With
/// `hashed`, shapes come as hashes.
pub(crate) fn verdicts(paths: &[PathBuf], hashed: bool) -> Result<Vec<Verdict>, String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/reference");
    let java = std::env::var("TX0_JAVA").unwrap_or_else(|_| "java".to_owned());
    let mut command = Command::new(java);
    command
        .args(["--add-modules", "jdk.compiler"])
        .args(["--add-exports", "jdk.compiler/com.sun.tools.javac.tree=ALL-UNNAMED"])
        .args(["--add-exports", "jdk.compiler/com.sun.tools.javac.code=ALL-UNNAMED"])
        .arg("-Xss64m")
        .arg(dir.join("Oracle.java"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if hashed {
        command.env("TX0_SHAPE_HASH", "1");
    }
    let mut child = command.spawn().map_err(|error| format!("cannot run java: {error}"))?;
    let mut input = String::new();
    for path in paths {
        input.push_str(&path.to_string_lossy());
        input.push('\n');
    }
    let mut stdin = child.stdin.take().expect("stdin is piped");
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let output = child.wait_with_output().map_err(|error| format!("java failed: {error}"))?;
    writer.join().expect("the writer thread finished").map_err(|error| format!("writing paths: {error}"))?;
    if !output.status.success() {
        return Err(format!("the reference parser failed:\n{}", String::from_utf8_lossy(&output.stderr)));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let verdicts: Vec<Verdict> = stdout
        .lines()
        .map(|line| {
            let mut fields = line.splitn(4, '\t');
            let rejected = fields.next() == Some("1");
            let message = fields.nth(1).unwrap_or_default().to_owned();
            let shape = fields.next().unwrap_or_default().to_owned();
            Verdict { rejected, message, shape }
        })
        .collect();
    if verdicts.len() != paths.len() {
        return Err(format!("{} verdicts for {} files", verdicts.len(), paths.len()));
    }
    Ok(verdicts)
}

/// The 64-bit FNV-1a hash of a shape in hexadecimal, as the reference computes it.
pub(crate) fn shape_hash(shape: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in shape.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// The shape of a tree in the reference's terms.
pub(crate) fn shape(tree: &SyntaxTree) -> String {
    let mut out = String::new();
    // A `;` between declarations at the top level is an empty statement to the compiler,
    // except in a compact source file, where it is dropped.
    let compact = tree.root().children().any(|child| matches!(child.kind(), METHOD_DECL | FIELD_DECL));
    for element in tree.root().elements() {
        match element.into_node() {
            Some(node) => emit(node, &mut out),
            None if element.kind() == SEMICOLON && !compact => out.push_str("EMPTY_STATEMENT()"),
            None => {}
        }
    }
    out
}

fn children(node: SyntaxNode<'_>, out: &mut String) {
    for child in node.children() {
        emit(child, out);
    }
}

fn wrap(kind: &str, node: SyntaxNode<'_>, out: &mut String) {
    write!(out, "{kind}(").unwrap();
    children(node, out);
    out.push(')');
}

/// The text of the tokens directly under `node`, such as the operator of a binary
/// expression.
fn operator(node: SyntaxNode<'_>) -> String {
    node.child_tokens().map(|token| String::from_utf8_lossy(token.text()).into_owned()).collect()
}

fn parent_kind(node: SyntaxNode<'_>) -> SyntaxKind {
    node.parent().map_or(SyntaxKind::ERROR, SyntaxNode::kind)
}

fn emit(node: SyntaxNode<'_>, out: &mut String) {
    let kind = node.kind();
    let name = match kind {
        MODIFIERS | ANNOTATION | TYPE_ARGS | TYPE_PARAMS | PRIMITIVE_TYPE | CLASS_TYPE | VAR_TYPE
        | ARRAY_TYPE | DIMS | WILDCARD | INTERSECTION_TYPE | UNION_TYPE | EXTENDS_CLAUSE
        | IMPLEMENTS_CLAUSE | PERMITS_CLAUSE | THROWS_CLAUSE | QUALIFIED_NAME | NAME => return,
        PACKAGE_DECL => "PACKAGE",
        IMPORT_DECL => "IMPORT",
        MODULE_DECL => "MODULE",
        REQUIRES_DIRECTIVE => "REQUIRES",
        EXPORTS_DIRECTIVE => "EXPORTS",
        OPENS_DIRECTIVE => "OPENS",
        USES_DIRECTIVE => "USES",
        PROVIDES_DIRECTIVE => "PROVIDES",
        CLASS_DECL => "CLASS",
        INTERFACE_DECL => "INTERFACE",
        ENUM_DECL => "ENUM",
        RECORD_DECL => "RECORD",
        ANNOTATION_TYPE_DECL => "ANNOTATION_TYPE",
        ENUM_CONSTANT => "ENUM_CONSTANT",
        CLASS_BODY => match parent_kind(node) {
            NEW_EXPR => "CLASS",
            ENUM_CONSTANT => "ENUM",
            _ => return children(node, out),
        },
        METHOD_DECL | CONSTRUCTOR_DECL | COMPACT_CONSTRUCTOR_DECL => "METHOD",
        DECLARATOR | PARAM | RECEIVER_PARAM | RECORD_COMPONENT => "VARIABLE",
        RESOURCE if node.child(NAME).is_some() => "VARIABLE",
        BLOCK => "BLOCK",
        EMPTY_STMT => "EMPTY_STATEMENT",
        EXPR_STMT => {
            let in_expression_rule = parent_kind(node) == SWITCH_RULE
                && node
                    .parent()
                    .and_then(SyntaxNode::parent)
                    .and_then(SyntaxNode::parent)
                    .map(SyntaxNode::kind)
                    == Some(SWITCH_EXPR);
            if in_expression_rule {
                return children(node, out);
            }
            "EXPRESSION_STATEMENT"
        }
        LABELED_STMT => "LABELED_STATEMENT",
        IF_STMT => return with_condition("IF", node, 0, out),
        WHILE_STMT => return with_condition("WHILE_LOOP", node, 0, out),
        DO_STMT => return with_condition("DO_WHILE_LOOP", node, 1, out),
        SWITCH_STMT => return with_condition("SWITCH", node, 0, out),
        SWITCH_EXPR => return with_condition("SWITCH_EXPRESSION", node, 0, out),
        SYNCHRONIZED_STMT => return with_condition("SYNCHRONIZED", node, 0, out),
        FOR_STMT => "FOR_LOOP",
        FOR_INIT | FOR_UPDATE => return for_clause(node, out),
        FOREACH_STMT => "ENHANCED_FOR_LOOP",
        SWITCH_GROUP | SWITCH_RULE => "CASE",
        SWITCH_LABEL => return switch_label(node, out),
        BREAK_STMT => "BREAK",
        CONTINUE_STMT => "CONTINUE",
        RETURN_STMT => "RETURN",
        THROW_STMT => "THROW",
        YIELD_STMT => "YIELD",
        ASSERT_STMT => "ASSERT",
        TRY_STMT => "TRY",
        CATCH_CLAUSE => "CATCH",
        LITERAL => "LITERAL",
        METHOD_CALL => "METHOD_INVOCATION",
        NEW_EXPR => "NEW_CLASS",
        NEW_ARRAY_EXPR => return new_array(node, out),
        ARRAY_INIT | ELEMENT_VALUE_ARRAY => "NEW_ARRAY",
        ARRAY_ACCESS => "ARRAY_ACCESS",
        METHOD_REF => "MEMBER_REFERENCE",
        LAMBDA_EXPR => "LAMBDA_EXPRESSION",
        PAREN_EXPR => "PARENTHESIZED",
        CAST_EXPR => "TYPE_CAST",
        CONDITIONAL_EXPR => "CONDITIONAL_EXPRESSION",
        INSTANCEOF_EXPR => "INSTANCE_OF",
        TYPE_PATTERN => {
            out.push_str("BINDING_PATTERN(VARIABLE())");
            return;
        }
        RECORD_PATTERN => "DECONSTRUCTION_PATTERN",
        UNNAMED_PATTERN => "ANY_PATTERN",
        PREFIX_EXPR | POSTFIX_EXPR | BINARY_EXPR | ASSIGN_EXPR => return operation(node, out),
        _ => return children(node, out),
    };
    wrap(name, node, out);
}

/// The initialization or update of a `for` loop, whose expressions are statements to the
/// compiler.
fn for_clause(node: SyntaxNode<'_>, out: &mut String) {
    for child in node.children() {
        if child.kind() == LOCAL_VAR_DECL {
            emit(child, out);
        } else {
            out.push_str("EXPRESSION_STATEMENT(");
            emit(child, out);
            out.push(')');
        }
    }
}

/// An array creation, which holds the elements of its initializer.
fn new_array(node: SyntaxNode<'_>, out: &mut String) {
    out.push_str("NEW_ARRAY(");
    for child in node.children() {
        if child.kind() == ARRAY_INIT {
            children(child, out);
        } else {
            emit(child, out);
        }
    }
    out.push(')');
}

/// An expression with an operator, named by the operator.
fn operation(node: SyntaxNode<'_>, out: &mut String) {
    let op = operator(node);
    let name = match node.kind() {
        PREFIX_EXPR => {
            // The compiler reads a minus before a decimal integer as part of the literal.
            let negative_literal = op == "-"
                && node.first_child().is_some_and(|operand| {
                    operand.kind() == LITERAL
                        && operand.first_token().is_some_and(|token| {
                            token.kind() == INT_LITERAL
                                && token.text().first().is_some_and(|b| (b'1'..=b'9').contains(b))
                        })
                });
            if negative_literal {
                out.push_str("LITERAL()");
                return;
            }
            match op.as_str() {
                "++" => "PREFIX_INCREMENT",
                "--" => "PREFIX_DECREMENT",
                "+" => "UNARY_PLUS",
                "-" => "UNARY_MINUS",
                "~" => "BITWISE_COMPLEMENT",
                _ => "LOGICAL_COMPLEMENT",
            }
        }
        POSTFIX_EXPR if op == "++" => "POSTFIX_INCREMENT",
        POSTFIX_EXPR => "POSTFIX_DECREMENT",
        BINARY_EXPR => {
            if op == "+" && !matches!(parent_kind(node), BINARY_EXPR | INSTANCEOF_EXPR) {
                return concatenation(node, out);
            }
            binary_name(&op)
        }
        _ => match op.as_str() {
            "=" => "ASSIGNMENT",
            "*=" => "MULTIPLY_ASSIGNMENT",
            "/=" => "DIVIDE_ASSIGNMENT",
            "%=" => "REMAINDER_ASSIGNMENT",
            "+=" => "PLUS_ASSIGNMENT",
            "-=" => "MINUS_ASSIGNMENT",
            "<<=" => "LEFT_SHIFT_ASSIGNMENT",
            ">>=" => "RIGHT_SHIFT_ASSIGNMENT",
            ">>>=" => "UNSIGNED_RIGHT_SHIFT_ASSIGNMENT",
            "&=" => "AND_ASSIGNMENT",
            "^=" => "XOR_ASSIGNMENT",
            _ => "OR_ASSIGNMENT",
        },
    };
    wrap(name, node, out);
}

fn binary_name(op: &str) -> &'static str {
    match op {
        "*" => "MULTIPLY",
        "/" => "DIVIDE",
        "%" => "REMAINDER",
        "+" => "PLUS",
        "-" => "MINUS",
        "<<" => "LEFT_SHIFT",
        ">>" => "RIGHT_SHIFT",
        ">>>" => "UNSIGNED_RIGHT_SHIFT",
        "<" => "LESS_THAN",
        ">" => "GREATER_THAN",
        "<=" => "LESS_THAN_EQUAL",
        ">=" => "GREATER_THAN_EQUAL",
        "==" => "EQUAL_TO",
        "!=" => "NOT_EQUAL_TO",
        "&" => "AND",
        "^" => "XOR",
        "|" => "OR",
        "&&" => "CONDITIONAL_AND",
        _ => "CONDITIONAL_OR",
    }
}

/// A statement whose child node at `index` is a condition in parentheses, which the
/// compiler keeps as a parenthesized expression.
fn with_condition(kind: &str, node: SyntaxNode<'_>, index: usize, out: &mut String) {
    write!(out, "{kind}(").unwrap();
    for (at, child) in node.children().enumerate() {
        if at == index {
            out.push_str("PARENTHESIZED(");
            emit(child, out);
            out.push(')');
        } else {
            emit(child, out);
        }
    }
    out.push(')');
}

/// The items of a `case` label: constants, patterns and `default`.
fn switch_label(node: SyntaxNode<'_>, out: &mut String) {
    let mut any = false;
    for element in node.elements() {
        if let Some(child) = element.into_node() {
            match child.kind() {
                TYPE_PATTERN | RECORD_PATTERN | UNNAMED_PATTERN => {
                    out.push_str("PATTERN_CASE_LABEL(");
                    emit(child, out);
                    out.push(')');
                }
                GUARD => children(child, out),
                _ => {
                    out.push_str("CONSTANT_CASE_LABEL(");
                    emit(child, out);
                    out.push(')');
                }
            }
            any = true;
        } else if element.kind() == DEFAULT_KW {
            out.push_str("DEFAULT_CASE_LABEL()");
            any = true;
        }
    }
    let _ = any;
}

/// A chain of `+` at the top of a binary expression. The compiler joins adjacent string
/// literals in such a chain into one literal, as in `"a" + "b" + x`.
fn concatenation(node: SyntaxNode<'_>, out: &mut String) {
    let mut operands = Vec::new();
    let mut current = node;
    while current.kind() == BINARY_EXPR && operator(current) == "+" {
        let mut nodes = current.children();
        let (Some(left), Some(right)) = (nodes.next(), nodes.next()) else { break };
        operands.push(right);
        current = left;
    }
    operands.push(current);
    operands.reverse();
    let is_string = |operand: &SyntaxNode<'_>| {
        operand.kind() == LITERAL
            && operand.first_token().is_some_and(|token| matches!(token.kind(), STRING_LITERAL | TEXT_BLOCK))
    };
    // Runs of string literals become one literal each.
    let mut merged: Vec<Option<SyntaxNode<'_>>> = Vec::new();
    let mut index = 0;
    while index < operands.len() {
        let mut end = index;
        while end < operands.len() && is_string(&operands[end]) {
            end += 1;
        }
        if end - index >= 2 {
            merged.push(None);
            index = end;
        } else {
            merged.push(Some(operands[index]));
            index += 1;
        }
    }
    for _ in 1..merged.len() {
        out.push_str("PLUS(");
    }
    for (at, operand) in merged.iter().enumerate() {
        match operand {
            Some(operand) => emit(*operand, out),
            None => out.push_str("LITERAL()"),
        }
        if at > 0 {
            out.push(')');
        }
    }
}
