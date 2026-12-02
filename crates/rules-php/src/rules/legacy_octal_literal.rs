use tx0_diagnostics::Applicability;
use tx0_php::kind::{INT, LITERAL};
use tx0_rule::{Context, replace};

rule! {
    /// `0755`: a leading zero makes an integer octal, which is easy to read as decimal.
    /// PHP 8.1 added the explicit prefix `0o`; the fix writes it, for code that needs PHP
    /// 8.1 or later.
    ///
    /// Reported only where `composer.json` requires PHP 8.1 or later.
    LegacyOctalLiteral,
    "legacy-octal-literal",
    All,
    Note,
    ["style"],
    "an octal number is written with only a leading zero",
    php: (8, 1),
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for literal in cx.nodes_of(LITERAL) {
        let Some(token) = literal.first_token().filter(|t| t.kind() == INT) else { continue };
        let text = token.text();
        if text.len() > 1 && text[0] == b'0' && text[1..].iter().all(|b| b.is_ascii_digit() || *b == b'_') {
            found.push((literal, String::from_utf8_lossy(text).into_owned()));
        }
    }
    for (literal, text) in found {
        let digits = text.trim_start_matches('0');
        let digits = if digits.is_empty() { "0" } else { digits };
        cx.report(literal, format!("`{text}` is octal"))
            .fix(
                Applicability::Unsafe,
                "write the `0o` prefix (PHP 8.1)",
                vec![replace(literal, format!("0o{digits}"))],
            )
            .emit();
    }
}
