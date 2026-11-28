use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    CLASS_BODY, CLASS_DECL, CLASS_TYPE, EXPR_STMT, EXTENDS_CLAUSE, IDENT, NAME, NEW_EXPR, SWITCH_EXPR,
    SWITCH_RULE, TRY_STMT, TYPE_ARGS,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{SyntaxNode, SyntaxTree};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{one_line, recovered};

/// `new IllegalStateException("closed");` on a line of its own: the exception is created
/// and dropped, and nothing is thrown. `throw` was left out.
///
/// The class must be one of the common exceptions of `java.lang`, `java.io` and
/// `java.util`, named so that it resolves to that class, or a class of this file that
/// extends one, directly or through other such classes. A statement directly in a `try`
/// block is left alone, since tests create exceptions with bad arguments there to check
/// that this fails.
pub(crate) struct UnthrownException(RuleInfo);

impl UnthrownException {
    pub(crate) fn new() -> Self {
        Self(info(
            "unthrown-exception",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an exception is created and dropped instead of thrown",
        ))
    }
}

impl Default for UnthrownException {
    fn default() -> Self {
        Self::new()
    }
}

/// Throwables whose constructors do nothing but record their arguments.
const KNOWN: [&str; 36] = [
    "java.io.EOFException",
    "java.io.FileNotFoundException",
    "java.io.IOException",
    "java.io.UncheckedIOException",
    "java.lang.ArithmeticException",
    "java.lang.ArrayIndexOutOfBoundsException",
    "java.lang.ArrayStoreException",
    "java.lang.AssertionError",
    "java.lang.ClassCastException",
    "java.lang.ClassNotFoundException",
    "java.lang.CloneNotSupportedException",
    "java.lang.Error",
    "java.lang.Exception",
    "java.lang.IllegalAccessException",
    "java.lang.IllegalArgumentException",
    "java.lang.IllegalMonitorStateException",
    "java.lang.IllegalStateException",
    "java.lang.IndexOutOfBoundsException",
    "java.lang.InstantiationException",
    "java.lang.InternalError",
    "java.lang.InterruptedException",
    "java.lang.LinkageError",
    "java.lang.NegativeArraySizeException",
    "java.lang.NoSuchFieldException",
    "java.lang.NoSuchMethodException",
    "java.lang.NullPointerException",
    "java.lang.NumberFormatException",
    "java.lang.OutOfMemoryError",
    "java.lang.ReflectiveOperationException",
    "java.lang.RuntimeException",
    "java.lang.SecurityException",
    "java.lang.StackOverflowError",
    "java.lang.StringIndexOutOfBoundsException",
    "java.lang.Throwable",
    "java.lang.UnsupportedOperationException",
    "java.util.NoSuchElementException",
];

impl Rule for UnthrownException {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let mut scopes = None;
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(new) = stmt.first_child().filter(|n| n.kind() == NEW_EXPR) else { continue };
            let Some(class) = new.child(CLASS_TYPE).filter(|_| new.child(CLASS_BODY).is_none()) else {
                continue;
            };
            let in_try = stmt.parent().and_then(SyntaxNode::parent).is_some_and(|p| p.kind() == TRY_STMT);
            if in_try || yields(stmt) || recovered(stmt) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if !is_exception(tree, scopes, class, 0) {
                continue;
            }
            let name = one_line(cx, class);
            cx.report(new, format!("this `{name}` is created but not thrown"))
                .note("an exception has an effect only when it is thrown")
                .emit();
        }
    }
}

/// Whether a statement is the value of a rule of a switch expression, as in
/// `case 0 -> new IOException()`, rather than a statement on its own.
fn yields(stmt: SyntaxNode<'_>) -> bool {
    let rule = stmt.parent().filter(|p| p.kind() == SWITCH_RULE);
    rule.and_then(SyntaxNode::parent).and_then(SyntaxNode::parent).is_some_and(|s| s.kind() == SWITCH_EXPR)
}

/// How many classes of the file extending each other are followed.
const DEPTH: u32 = 16;

/// Whether a class type names a known exception or a class of this file that extends one.
fn is_exception(tree: &SyntaxTree, scopes: &Scopes<'_>, class: SyntaxNode<'_>, depth: u32) -> bool {
    if class.child(TYPE_ARGS).is_some() {
        return false;
    }
    let names: Vec<&[u8]> =
        class.child_tokens().filter(|t| t.kind() == IDENT).map(tx0_syntax::SyntaxToken::text).collect();
    let text = names.join(&b'.');
    if let [simple] = names.as_slice() {
        if KNOWN.iter().any(|q| scopes.type_is(simple, q)) {
            return true;
        }
    } else if KNOWN.iter().any(|q| q.as_bytes() == text.as_slice()) {
        return true;
    }
    let [simple] = names.as_slice() else { return false };
    if depth >= DEPTH {
        return false;
    }
    let mut declared = tree
        .root()
        .descendants()
        .filter(|n| n.kind() == CLASS_DECL && n.child(NAME).is_some_and(|name| name.text() == *simple));
    let (Some(declaration), None) = (declared.next(), declared.next()) else { return false };
    let parent = declaration.child(EXTENDS_CLAUSE).and_then(|e| e.child(CLASS_TYPE));
    parent.is_some_and(|p| is_exception(tree, scopes, p, depth + 1))
}
