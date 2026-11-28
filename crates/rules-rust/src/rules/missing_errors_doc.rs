use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// Callers of a function that can fail need to know when it fails. The Rust API guidelines
    /// put that in an `# Errors` section of the documentation.
    MissingErrorsDoc, "undocumented-errors", Strict, Warning, ["maintainability"],
    "a documented public function returns `Result` but its documentation has no `# Errors` section"
}

impl MissingErrorsDoc {
    fn run(cx: &mut Context<'_>) {
        for function in cx.nodes_of(FN) {
            if function.child(VISIBILITY).is_none_or(|v| cx.text_of(v) != "pub") {
                continue;
            }
            let Some(ret) = function.child(RET_TYPE) else { continue };
            let returned = ret.first_child().map(path_text).unwrap_or_default();
            if returned != "Result" && !returned.ends_with("::Result") {
                continue;
            }
            let Some(first) = function.first_token() else { continue };
            let docs: String = first
                .leading_trivia()
                .filter(|p| p.kind() == DOC_COMMENT)
                .map(|p| String::from_utf8_lossy(p.text()).into_owned())
                .collect();
            let attr_docs = attrs(function).any(|a| path_text(a) == "doc");
            if docs.is_empty() || docs.contains("# Errors") || attr_docs {
                continue;
            }
            let name = item_name(function).unwrap_or("this function").to_owned();
            cx.report(
                function.child(NAME).unwrap_or(function),
                format!("the documentation of `{name}` does not say when it returns an error"),
            )
            .note("add an `# Errors` section")
            .emit();
        }
    }
}
