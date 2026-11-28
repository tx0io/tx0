use tx0_php::kind::*;
use tx0_rule::Context;

rule! {
    /// `catch (Exception $e)` in a namespaced file without `use Exception;`: the name means
    /// `App\Exception`, a class that usually does not exist, so the clause never matches
    /// and the exception it was written for goes on up. Write `\Exception` or import it.
    /// Files that declare or import a class of that name are left alone; a namespace that
    /// declares its own `Exception` in another file is fine, which is why the rule is not
    /// in the default set.
    UnqualifiedCatchInNamespace,
    "unqualified-catch-in-namespace",
    Recommended,
    Warning,
    ["bug"],
    "a `catch` in a namespace names a global exception class without `\\` or an import",
}

const GLOBAL: [&str; 20] = [
    "Exception",
    "Throwable",
    "Error",
    "TypeError",
    "ValueError",
    "ArgumentCountError",
    "ArithmeticError",
    "DivisionByZeroError",
    "JsonException",
    "RuntimeException",
    "LogicException",
    "InvalidArgumentException",
    "DomainException",
    "LengthException",
    "OutOfRangeException",
    "OutOfBoundsException",
    "RangeException",
    "UnexpectedValueException",
    "BadMethodCallException",
    "PDOException",
];

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("namespace ") || !cx.text().contains("catch") {
        return;
    }
    if cx.nodes_of(NAMESPACE_DECL).next().is_none() {
        return;
    }
    let imported: Vec<String> = cx
        .nodes_of(USE_ITEM)
        .map(|u| {
            let alias = u.child(NAME).map(|n| String::from_utf8_lossy(n.text()).into_owned());
            alias.unwrap_or_else(|| {
                let text = String::from_utf8_lossy(u.text()).into_owned();
                text.rsplit('\\').next().unwrap_or_default().trim().to_owned()
            })
        })
        .collect();
    let declared: Vec<String> = crate::syntax::CLASSES
        .into_iter()
        .flat_map(|k| cx.nodes_of(k))
        .filter_map(|c| c.child(NAME))
        .map(crate::syntax::text)
        .collect();
    let mut found = Vec::new();
    for clause in cx.nodes_of(CATCH_CLAUSE) {
        for ty in clause.children().filter(|c| c.kind() == NAMED_TYPE) {
            let text = crate::syntax::text(ty);
            if GLOBAL.contains(&text.as_str())
                && !imported.iter().any(|i| i.eq_ignore_ascii_case(&text))
                && !declared.iter().any(|d| d.eq_ignore_ascii_case(&text))
            {
                found.push((ty, text));
            }
        }
    }
    for (ty, text) in found {
        cx.report(ty, format!("`{text}` here names a class of the current namespace"))
            .note(format!("write `\\{text}` or import it with `use {text};`"))
            .emit();
    }
}
