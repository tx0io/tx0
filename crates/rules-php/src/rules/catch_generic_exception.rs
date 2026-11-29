use tx0_php::kind::{CATCH_CLAUSE, NAMED_TYPE};
use tx0_rule::Context;

rule! {
    /// `catch (\Exception $e)` or `catch (\Throwable $e)`: catching everything also catches
    /// the errors nobody planned for, such as a `TypeError` from a bug, and handles them as
    /// if they were the expected failure. Catch the exceptions the code in the `try` is
    /// known to throw. Top-level handlers that log and report everything are the
    /// exception to the rule, which is why it is in the strict set.
    CatchGenericException,
    "catch-generic-exception",
    Strict,
    Warning,
    ["smell"],
    "a `catch` catches `Exception`, `Error` or `Throwable` as a whole",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for clause in cx.nodes_of(CATCH_CLAUSE) {
        for ty in clause.children().filter(|c| c.kind() == NAMED_TYPE) {
            let text = String::from_utf8_lossy(ty.text()).trim_start_matches('\\').to_owned();
            if matches!(text.as_str(), "Exception" | "Throwable" | "Error") {
                found.push((ty, text));
            }
        }
    }
    for (ty, text) in found {
        cx.report(ty, format!("`{text}` catches more than the code here can be expected to throw"))
            .note("catch the specific exceptions")
            .emit();
    }
}
