//! A `lang`, `xml:lang` or `hreflang` value that is not a language tag: `en_US` with an
//! underscore, a language written out as `english`, or characters a tag cannot hold.
//! Assistive technology and browsers do not recognize it and fall back to a guess.
//! Language tags follow BCP 47: a primary language of two or three letters, then subtags
//! separated by hyphens.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    InvalidLanguageTag,
    "invalid-language-tag",
    Default,
    ["bug", "accessibility"],
    "a language attribute does not hold a language tag"
);

const SPELLED_OUT: &[&str] = &[
    "english",
    "german",
    "deutsch",
    "french",
    "francais",
    "spanish",
    "espanol",
    "italian",
    "italiano",
    "portuguese",
    "russian",
    "chinese",
    "japanese",
    "korean",
    "dutch",
    "swedish",
    "polish",
    "turkish",
    "arabic",
];

/// Whether a value has the shape of a BCP 47 tag.
pub(crate) fn well_formed(tag: &str) -> bool {
    let mut parts = tag.split('-');
    let Some(first) = parts.next() else { return false };
    let first_ok = (2..=8).contains(&first.len()) && first.bytes().all(|b| b.is_ascii_alphabetic())
        || first.eq_ignore_ascii_case("x")
        || first.eq_ignore_ascii_case("i");
    first_ok
        && !SPELLED_OUT.contains(&first.to_ascii_lowercase().as_str())
        && parts.all(|p| (1..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
}

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        for name in ["lang", "xml:lang", "hreflang"] {
            if element.unknown(name) {
                continue;
            }
            let Some(value) = element.value(name) else { continue };
            if value.is_empty() || (name == "hreflang" && value.eq_ignore_ascii_case("x-default")) {
                continue;
            }
            if !well_formed(value) {
                at_attr(
                    cx,
                    &doc,
                    element,
                    name,
                    format!("`{value}` is not a language tag such as `en` or `pt-BR`"),
                );
            }
        }
    }
}
