use tx0_php::kind::{ABSTRACT_KW, LITERAL, METHOD_DECL, PRIVATE_KW, PROTECTED_KW};
use tx0_rule::Context;

use super::phpunit::test_class;
use crate::syntax::{declared_name, has_modifier, method_calls, string_value};

rule! {
    /// `private function testRejectsEmptyName()` in a test class looks like a test, but
    /// `PHPUnit` runs only public methods. The test never runs, and nothing reports that.
    ///
    /// Reported is a private or protected method of a test class whose name starts with
    /// `test` followed by an upper case letter, a digit or `_`, when the file neither calls
    /// a method of that name nor holds it in a string, so that it is not a helper.
    TestMethodNotPublic,
    "test-method-not-public",
    Recommended,
    Warning,
    ["bug"],
    "a method named like a test is not public, so PHPUnit never runs it",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("function test") {
        return;
    }
    // The names of the methods the file calls, and the strings it holds, which may name a
    // method for a callable or a data provider.
    let mut used: Vec<String> = method_calls(cx).map(|(_, name)| name.as_str().to_owned()).collect();
    used.extend(cx.nodes_of(LITERAL).filter_map(string_value).map(|s| s.to_ascii_lowercase()));
    let mut found = Vec::new();
    for method in cx.nodes_of(METHOD_DECL) {
        if !(has_modifier(method, PRIVATE_KW) || has_modifier(method, PROTECTED_KW))
            || has_modifier(method, ABSTRACT_KW)
        {
            continue;
        }
        let Some(name) = declared_name(method) else { continue };
        let Ok(name_text) = std::str::from_utf8(name.text()) else { continue };
        let Some(rest) = name_text.strip_prefix("test") else { continue };
        if !rest.starts_with(|c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') {
            continue;
        }
        if used.contains(&name_text.to_ascii_lowercase()) || test_class(method).is_none() {
            continue;
        }
        found.push((name, name_text.to_owned()));
    }
    for (name, text) in found {
        cx.report(name, format!("`{text}` is not public, so PHPUnit does not run it")).emit();
    }
}
