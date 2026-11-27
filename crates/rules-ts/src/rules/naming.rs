//! Case styles of names, as the naming rules check them.

use tx0_rule::Context;
use tx0_syntax::SyntaxToken;

use super::shape;

/// The styles a naming rule accepts, as `camelCase|PascalCase`, and the names it allows.
pub(super) const STYLES_HELP: &str =
    "the accepted case styles, separated by `|`: `camelCase`, `PascalCase`, `UPPER_CASE` or `snake_case`";

/// Whether a name follows one of the styles in `styles`, a list separated by `|`. Leading
/// and trailing underscores and dollar signs, as in `_private` or `$el`, are ignored, and
/// so are names made only of them. Unknown style names accept every name, so that a typo
/// in the configuration does not flood a project with findings.
pub(super) fn follows(name: &str, styles: &str) -> bool {
    let core = name.trim_matches(|c| c == '_' || c == '$');
    if core.is_empty() || !core.is_ascii() {
        return true;
    }
    styles.split('|').map(str::trim).any(|style| match style {
        "camelCase" => {
            core.starts_with(|c: char| c.is_ascii_lowercase())
                && core.chars().all(|c| c.is_ascii_alphanumeric())
        }
        "PascalCase" => {
            core.starts_with(|c: char| c.is_ascii_uppercase())
                && core.chars().all(|c| c.is_ascii_alphanumeric())
        }
        "UPPER_CASE" => {
            core.starts_with(|c: char| c.is_ascii_uppercase())
                && core.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        }
        "snake_case" => {
            core.starts_with(|c: char| c.is_ascii_lowercase())
                && core.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        }
        _ => true,
    })
}

/// Reports a name that does not follow the styles of the rule's `style` parameter.
pub(super) fn check(cx: &mut Context<'_>, name: SyntaxToken<'_>, what: &str) {
    let styles = cx.string("style");
    let text = String::from_utf8_lossy(name.text()).into_owned();
    if follows(&text, styles) {
        return;
    }
    let message = format!("the {what} `{text}` is not written in {}", styles.replace('|', " or "));
    cx.report_span(shape::span_of(name), crate::symbol(name.parent()), message).emit();
}

#[cfg(test)]
mod tests {
    use super::follows;

    #[test]
    fn styles() {
        for (name, styles, expected) in [
            ("fooBar", "camelCase", true),
            ("FooBar", "camelCase", false),
            ("foo_bar", "camelCase", false),
            ("_fooBar", "camelCase", true),
            ("$el", "camelCase", true),
            ("FooBar", "PascalCase", true),
            ("fooBar", "PascalCase|camelCase", true),
            ("MAX_SIZE", "UPPER_CASE", true),
            ("MAX_size", "UPPER_CASE", false),
            ("max_size2", "snake_case", true),
            ("x", "PascalCase", false),
            ("__", "PascalCase", true),
            ("grüße", "camelCase", true),
            ("Anything", "kebab-case", true),
        ] {
            assert_eq!(follows(name, styles), expected, "{name} {styles}");
        }
    }
}
