use tx0_php::kind::{ATTRIBUTE, ATTRIBUTE_LIST, CLASS_BODY, METHOD_DECL, STATIC_KW};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{declared_name, has_modifier, string_value};

rule! {
    /// `#[DataProvider('cases')]` on a test whose `cases()` method is not static: the
    /// attribute exists since `PHPUnit` 10, which deprecates data providers that are not
    /// static, and `PHPUnit` 11 refuses them, so the test errors instead of running.
    ///
    /// Reported is a provider that a `DataProvider` attribute names and that the same class
    /// declares without `static`. Providers named in `@dataProvider` doc comments are left
    /// alone, since the versions before 10 accept them.
    DataProviderNotStatic,
    "data-provider-not-static",
    Strict,
    Warning,
    ["bug", "test"],
    "a data provider named by a `DataProvider` attribute is not static",
}

/// The provider names of the `DataProvider` attributes of a method.
fn providers(method: SyntaxNode<'_>) -> Vec<String> {
    method
        .children()
        .filter(|c| c.kind() == ATTRIBUTE_LIST)
        .flat_map(SyntaxNode::children)
        .filter(|a| a.kind() == ATTRIBUTE)
        .filter(|a| {
            a.first_token().is_some_and(|t| {
                let text = t.text();
                let short = text.rsplit(|&b| b == b'\\').next().unwrap_or(text);
                short == b"DataProvider"
            })
        })
        .filter_map(|a| a.first_child().and_then(|args| args.first_child()).and_then(string_value))
        .collect()
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("DataProvider(") {
        return;
    }
    let mut found = Vec::new();
    for body in cx.nodes_of(CLASS_BODY) {
        let methods: Vec<_> = body.children().filter(|c| c.kind() == METHOD_DECL).collect();
        let mut wanted: Vec<String> = methods.iter().flat_map(|m| providers(*m)).collect();
        wanted.sort_unstable();
        wanted.dedup();
        for name in wanted {
            let provider = methods.iter().find(|m| {
                declared_name(**m)
                    .is_some_and(|n| String::from_utf8_lossy(n.text()).eq_ignore_ascii_case(&name))
            });
            if let Some(&provider) = provider
                && !has_modifier(provider, STATIC_KW)
                && let Some(declared) = declared_name(provider)
            {
                found.push((declared, name));
            }
        }
    }
    for (node, name) in found {
        cx.report(node, format!("the data provider `{name}` is not static"))
            .note("declare it `public static`; PHPUnit 10 deprecates other providers and PHPUnit 11 refuses them")
            .emit();
    }
}
