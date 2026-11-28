//! Keeping secrets out of the output.
//!
//! Some findings point at a credential written into a file. Every output format shows the
//! code a finding points at, so the code of these findings is masked before it is shown:
//! all but its first few characters become `*`. Masking keeps the length in bytes, so the
//! spans of other findings in the same text stay where they were.

use crate::{Finding, Span};

/// The prefix of the ids of the rules whose findings point at a secret.
pub const SECRET_RULES: &str = "tx0/secrets:";

/// Whether the findings of a rule point at a secret.
#[must_use]
pub fn covers_secret(rule: &str) -> bool {
    rule.starts_with(SECRET_RULES)
}

/// How many characters of a secret of `chars` characters stay visible: none of a short
/// one, and never more than four, which for any key worth finding leaves far more hidden
/// than can be guessed.
fn visible(chars: usize) -> usize {
    match chars {
        0..12 => 0,
        12..24 => 2,
        _ => 4,
    }
}

/// A secret as findings show it: its first characters and a `*` for every other byte.
#[must_use]
pub fn mask(secret: &str) -> String {
    let keep = visible(secret.chars().count());
    secret
        .chars()
        .enumerate()
        .flat_map(|(i, c)| {
            let shown = if i < keep { Some(c) } else { None };
            let stars = if shown.is_some() { 0 } else { c.len_utf8() };
            shown.into_iter().chain(std::iter::repeat_n('*', stars))
        })
        .collect()
}

/// `text` with the code of every finding of `findings` that points at a secret masked by
/// [`mask`], or `None` when there is none.
pub fn mask_secrets<'f>(text: &str, findings: impl IntoIterator<Item = &'f Finding>) -> Option<String> {
    mask_spans(text, findings.into_iter().filter(|f| covers_secret(&f.rule)).map(|f| f.span))
}

/// `text` with every span of `spans` masked by [`mask`], or `None` when none applies.
pub fn mask_spans(text: &str, spans: impl IntoIterator<Item = Span>) -> Option<String> {
    let mut spans: Vec<(usize, usize)> = spans
        .into_iter()
        .map(|span| (span.start as usize, span.end as usize))
        .filter(|&(start, end)| start < end && text.is_char_boundary(start) && text.is_char_boundary(end))
        .filter(|&(_, end)| end <= text.len())
        .collect();
    if spans.is_empty() {
        return None;
    }
    spans.sort_unstable();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (start, end) in spans {
        // Overlapping spans are masked as one.
        let start = start.max(at);
        if start >= end {
            continue;
        }
        out.push_str(&text[at..start]);
        out.push_str(&mask(&text[start..end]));
        at = end;
    }
    out.push_str(&text[at..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::{mask, mask_secrets};
    use crate::{Finding, Severity, Span, identity};

    fn finding(rule: &str, start: u32, end: u32) -> Finding {
        Finding {
            rule: rule.to_owned(),
            severity: Severity::Error,
            path: "a".to_owned(),
            span: Span::new(start, end),
            message: String::new(),
            labels: Vec::new(),
            notes: Vec::new(),
            fix: None,
            identity: identity(rule, "", "", 0),
        }
    }

    #[test]
    fn masks_keep_the_length_in_bytes_and_show_little() {
        assert_eq!(mask("hunter2"), "*******");
        assert_eq!(mask("abcdefghijklmnop"), "ab**************");
        assert_eq!(mask("tok_0123456789abcdefghijklmn"), "tok_************************");
        assert_eq!(mask("pässwört-geheim").len(), "pässwört-geheim".len());
    }

    #[test]
    fn only_findings_of_secret_rules_are_masked() {
        let text = "a = 'hunter2'\nb = 'visible'\n";
        let findings = [finding("tx0/secrets:password", 5, 12), finding("tx0/go:x", 19, 26)];
        let masked = mask_secrets(text, &findings).unwrap();
        assert_eq!(masked, "a = '*******'\nb = 'visible'\n");
        assert!(mask_secrets(text, &findings[1..]).is_none());
    }
}
