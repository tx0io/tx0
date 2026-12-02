mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn fstring_without_placeholders() {
    example(
        "fstring-without-placeholders",
        r#"
def report(name, log):
    log(f"done")  # want "this f-string has no replacement fields"
    log(F'{{braces}}')  # want "this f-string has no replacement fields"
    log(f"part one " f"part two")  # want "this f-string has no replacement fields"
    log(f"{name} " f"and more")
    log(f"{name!r:>10}")
    log("plain")
    log(t"template")
"#,
    );
}

#[test]
fn fixes_keep_the_string() {
    let cases = [
        (r#"x = f"done""#, r#"x = "done""#),
        (r"x = rf'\d{{2}}'", r"x = r'\d{2}'"),
        (r#"x = F"a" f'b'"#, r#"x = "a" 'b'"#),
        (r#"x = f"""{{}}""""#, r#"x = """{}""""#),
    ];
    for (before, after) in cases {
        let text = format!("{before}\n");
        assert_eq!(
            fixed("fstring-without-placeholders", &text),
            (format!("{after}\n"), vec![Applicability::Unsafe]),
            "{before}"
        );
    }
}
