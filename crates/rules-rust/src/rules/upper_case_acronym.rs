use tx0_rule::Context;
use tx0_rust::kind::*;

declare! {
    /// Rust's naming guidelines treat acronyms as words in camel case: `HttpServer`, `Uuid`.
    /// Runs of capitals make the word boundaries hard to see.
    UpperCaseAcronym, "upper-case-acronym-in-name", Strict, Warning, ["style"],
    "a type name writes an acronym in capitals, as `HTTPServer`, against Rust's camel case convention"
}

impl UpperCaseAcronym {
    fn run(cx: &mut Context<'_>) {
        for item in cx.nodes_of(STRUCT).chain(cx.nodes_of(ENUM)).chain(cx.nodes_of(TRAIT)) {
            let Some(name) = item.child(NAME) else { continue };
            let written = cx.text_of(name);
            let mut run = 0;
            let mut longest = 0;
            for c in written.chars() {
                if c.is_ascii_uppercase() {
                    run += 1;
                    longest = longest.max(run);
                } else {
                    run = 0;
                }
            }
            let all_caps = written.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
            if longest >= 3 && !(all_caps && written.len() <= 4) {
                cx.report(name, format!("`{written}` writes an acronym in capitals")).emit();
            }
        }
    }
}
