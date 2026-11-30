//! What the rules about `PHPUnit` tests share: test classes, test methods and assertions.

use tx0_php::kind::{CLASS_BODY, CLASS_DECL, EXPR_STMT, EXTENDS_CLAUSE, METHOD_CALL, STATIC_CALL};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Name, lower_method_name};

/// Whether a class declaration extends a class named like a test case, such as
/// `TestCase`, `KernelTestCase` or `WebTestCase`.
pub(crate) fn is_test_class(class: SyntaxNode<'_>) -> bool {
    class.kind() == CLASS_DECL
        && class.child(EXTENDS_CLAUSE).is_some_and(|e| {
            let text = String::from_utf8_lossy(e.text());
            text.trim_end().ends_with("TestCase")
        })
}

/// The test class that a node is in, if any.
pub(crate) fn test_class(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.ancestors()
        .find(|a| a.kind() == CLASS_BODY)
        .and_then(SyntaxNode::parent)
        .filter(|c| is_test_class(*c))
}

/// The lowercase name of a call of a method of the test case itself: `$this->name(...)`,
/// `self::name(...)` or `static::name(...)`.
pub(crate) fn own_call(call: SyntaxNode<'_>) -> Option<Name<'_>> {
    let receiver = call.first_child()?;
    let text = receiver.text();
    let own = match call.kind() {
        METHOD_CALL => text == b"$this",
        STATIC_CALL => text.eq_ignore_ascii_case(b"self") || text.eq_ignore_ascii_case(b"static"),
        _ => false,
    };
    if own { lower_method_name(call) } else { None }
}

/// The call that a statement consists of, as `$this->fail();`.
pub(crate) fn statement_call(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    (stmt.kind() == EXPR_STMT).then(|| stmt.first_child()).flatten()
}

/// Whether a statement is a call of an assertion of the test case, `$this->assert...()`.
pub(crate) fn is_assertion(stmt: SyntaxNode<'_>) -> bool {
    statement_call(stmt).and_then(own_call).is_some_and(|n| n.as_str().starts_with("assert"))
}
