//! What the rules on test code ask: which methods are tests, which framework a file uses,
//! and whether a file is test code at all.

use tx0_java::kind::METHOD_DECL;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::decl;

/// The annotations that make a method a test in `JUnit` 4 and 5 and `TestNG`.
pub(crate) const TEST_ANNOTATIONS: [&str; 6] =
    ["Test", "ParameterizedTest", "RepeatedTest", "TestFactory", "TestTemplate", "Property"];

/// Whether a method is marked as a test.
pub(crate) fn is_test_method(method: SyntaxNode<'_>) -> bool {
    method.kind() == METHOD_DECL && TEST_ANNOTATIONS.iter().any(|a| decl::annotated(method, a))
}

/// The test methods of a file, in text order.
pub(crate) fn test_methods<'a>(cx: &Context<'a>) -> Vec<SyntaxNode<'a>> {
    if !cx.text().contains("Test") {
        return Vec::new();
    }
    let tree = cx.tree();
    let ids = cx.shared(|_| {
        TestMethods(
            cx.nodes_of(METHOD_DECL).filter(|m| is_test_method(*m)).map(tx0_syntax::SyntaxNode::id).collect(),
        )
    });
    ids.0.iter().map(|id| tree.node(*id)).collect()
}

/// The test methods of a file, by node.
struct TestMethods(Vec<tx0_syntax::NodeId>);

/// Whether the file imports anything from a package that starts with `prefix`.
pub(crate) fn imports_from(cx: &Context<'_>, prefix: &str) -> bool {
    crate::scope::Scopes::of(cx).imports().iter().any(|i| i.path.starts_with(prefix))
}
