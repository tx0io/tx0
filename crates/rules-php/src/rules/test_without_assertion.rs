use tx0_php::kind::{
    ABSTRACT_KW, ATTRIBUTE, ATTRIBUTE_LIST, BLOCK, CALL_EXPR, CLASS_BODY, DOC_COMMENT, LITERAL, METHOD_CALL,
    METHOD_DECL, PRIVATE_KW, PROTECTED_KW, STATIC_CALL,
};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use super::phpunit::{is_test_class, own_call};
use crate::syntax::{Call, declared_name, has_modifier, lower_method_name, string_value};

rule! {
    /// A test that asserts nothing passes whatever the code does: `$this->post('/songs',
    /// $data);` alone only checks that nothing threw. `PHPUnit` marks such a test risky,
    /// and the check it was meant to make is missing.
    ///
    /// Reported is a test method of a class that extends a `TestCase` when nothing in it
    /// may assert: no call whose name starts with `assert`, `expect`, `should`, `fail`,
    /// `mark` or `verify` (`$response->assertOk()`, `$this->expectException(...)`,
    /// `$mock->shouldReceive(...)`, `Mail::assertSent(...)`), and no call of a helper of
    /// the test case that may assert in turn. Helpers declared in the class are looked
    /// into; others, and every test of a class whose `tearDown` or `assertPostConditions`
    /// asserts, count as asserting, and so do methods of the class named in a string, as
    /// callbacks such as `array($this, 'check')`. Tests marked
    /// `#[DoesNotPerformAssertions]`, `@doesNotPerformAssertions` or an `@expected...`
    /// annotation (`@expectedException`, and `@expectedDeprecated` of `WordPress`) are left
    /// alone, and so are empty ones and those whose name says they check that nothing
    /// throws or fails.
    TestWithoutAssertion,
    "test-without-assertion",
    Recommended,
    Warning,
    ["bug", "test"],
    "a test makes no assertion, so it passes whatever the code does",
}

/// Prefixes of the names of calls that assert or set up an expectation.
const ASSERTING: [&str; 7] = ["assert", "expect", "should", "fail", "mark", "verify", "addtoassertioncount"];

/// Methods of the test case that send requests, set up state or make mocks, and assert
/// nothing themselves.
const SETUP: [&str; 44] = [
    "get",
    "post",
    "put",
    "patch",
    "delete",
    "options",
    "json",
    "getjson",
    "postjson",
    "putjson",
    "patchjson",
    "deletejson",
    "optionsjson",
    "call",
    "actingas",
    "be",
    "withheaders",
    "withheader",
    "withtoken",
    "withoutmiddleware",
    "withmiddleware",
    "withsession",
    "withcookie",
    "withcookies",
    "from",
    "followingredirects",
    "withoutexceptionhandling",
    "withexceptionhandling",
    "seed",
    "travel",
    "travelto",
    "freezetime",
    "freezesecond",
    "withoutvite",
    "createmock",
    "createstub",
    "createconfiguredmock",
    "getmockbuilder",
    "createpartialmock",
    "instance",
    "swap",
    "mock",
    "partialmock",
    "spy",
];

/// Whether a declaration says it asserts nothing or expects an exception.
fn exempt(decl: SyntaxNode<'_>) -> bool {
    let attribute =
        decl.children().filter(|c| c.kind() == ATTRIBUTE_LIST).flat_map(SyntaxNode::children).any(|a| {
            a.kind() == ATTRIBUTE
                && a.first_token().is_some_and(|t| {
                    let text = t.text();
                    text.rsplit(|&b| b == b'\\').next() == Some(b"DoesNotPerformAssertions".as_slice())
                })
        });
    attribute || doc_has(decl, b"@doesNotPerformAssertions") || doc_has(decl, b"@expected")
}

fn doc_has(decl: SyntaxNode<'_>, word: &[u8]) -> bool {
    decl.first_token().is_some_and(|t| {
        t.leading_trivia().any(|p| p.kind() == DOC_COMMENT && p.text().windows(word.len()).any(|w| w == word))
    })
}

/// Whether a test's name says it checks that nothing goes wrong, as
/// `test_import_fails_silently` or `testDoesNotThrow`: such a test passes when the code
/// runs through, which is what it means to check.
fn about_failures(method: SyntaxNode<'_>) -> bool {
    declared_name(method).is_some_and(|n| {
        let name = n.text().to_ascii_lowercase();
        [b"throw".as_slice(), b"exception", b"silent", b"error", b"crash", b"fail"]
            .iter()
            .any(|w| name.windows(w.len()).any(|x| x == *w))
    })
}

/// Whether a method is a test: public, and named `test...` or marked `#[Test]` or `@test`.
fn is_test(method: SyntaxNode<'_>) -> bool {
    if has_modifier(method, PRIVATE_KW)
        || has_modifier(method, PROTECTED_KW)
        || has_modifier(method, ABSTRACT_KW)
    {
        return false;
    }
    let named = declared_name(method).is_some_and(|n| n.text().starts_with(b"test"));
    let marked =
        method.children().filter(|c| c.kind() == ATTRIBUTE_LIST).flat_map(SyntaxNode::children).any(|a| {
            a.kind() == ATTRIBUTE
                && a.first_token()
                    .is_some_and(|t| t.text().rsplit(|&b| b == b'\\').next() == Some(b"Test".as_slice()))
        });
    named || marked || doc_has(method, b"@test")
}

/// Whether anything in `body` may assert, looking into the helpers of `methods` up to
/// `depth` calls deep.
fn may_assert(body: SyntaxNode<'_>, methods: &[SyntaxNode<'_>], depth: u32) -> bool {
    body.descendants().any(|node| {
        // A callback named by a string, as `array($this, 'check')`, may assert when it runs.
        if node.kind() == LITERAL
            && let Some(text) = string_value(node)
            && let Some(helper) = methods.iter().find(|m| {
                declared_name(**m)
                    .is_some_and(|n| String::from_utf8_lossy(n.text()).eq_ignore_ascii_case(&text))
            })
        {
            return depth == 0 || helper.child(BLOCK).is_none_or(|b| may_assert(b, methods, depth - 1));
        }
        let name = match node.kind() {
            CALL_EXPR => Call::of(node).map(|c| c.name().to_owned()),
            METHOD_CALL | STATIC_CALL => lower_method_name(node).map(|n| n.as_str().to_owned()),
            _ => None,
        };
        let Some(name) = name else { return false };
        if ASSERTING.iter().any(|p| name.starts_with(p)) {
            return true;
        }
        // `parent::testSomething()` runs a test of the parent class.
        if node.kind() == STATIC_CALL
            && node.first_child().is_some_and(|r| r.text().eq_ignore_ascii_case(b"parent"))
        {
            return true;
        }
        if node.kind() == CALL_EXPR || own_call(node).is_none() || SETUP.contains(&name.as_str()) {
            return false;
        }
        let helper = methods.iter().find(|m| {
            declared_name(**m).is_some_and(|n| String::from_utf8_lossy(n.text()).eq_ignore_ascii_case(&name))
        });
        match helper.and_then(|h| h.child(BLOCK)) {
            Some(block) if depth > 0 => may_assert(block, methods, depth - 1),
            Some(_) => true,
            None => true,
        }
    })
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("TestCase") {
        return;
    }
    let mut found = Vec::new();
    for body in cx.nodes_of(CLASS_BODY) {
        let Some(class) = body.parent().filter(|c| is_test_class(*c)) else { continue };
        if exempt(class) {
            continue;
        }
        let methods: Vec<_> = body.children().filter(|c| c.kind() == METHOD_DECL).collect();
        let hooks_assert = methods.iter().any(|m| {
            declared_name(*m).is_some_and(|n| {
                n.text().eq_ignore_ascii_case(b"teardown")
                    || n.text().eq_ignore_ascii_case(b"assertpostconditions")
            }) && m.child(BLOCK).is_some_and(|b| may_assert(b, &methods, 2))
        });
        if hooks_assert {
            continue;
        }
        for &method in &methods {
            if !is_test(method) || exempt(method) || about_failures(method) {
                continue;
            }
            let Some(block) = method.child(BLOCK) else { continue };
            if block.children().next().is_none() || may_assert(block, &methods, 3) {
                continue;
            }
            if let Some(name) = declared_name(method) {
                found.push((name, String::from_utf8_lossy(name.text()).into_owned()));
            }
        }
    }
    for (node, name) in found {
        cx.report(node, format!("`{name}` makes no assertion"))
            .note("assert the result, the response or the state the test is about")
            .emit();
    }
}
