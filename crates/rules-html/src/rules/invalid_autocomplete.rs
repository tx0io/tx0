//! An `autocomplete` value that is not an autofill token of the HTML standard, such as
//! `autocomplete="nope"` or `"false"`. Browsers ignore it and fall back to their own
//! guess, so the field is neither filled correctly nor kept free of autofill, and
//! assistive tools that rely on the token cannot tell the purpose of the field.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    InvalidAutocomplete,
    "invalid-autocomplete",
    Recommended,
    ["bug", "accessibility"],
    "a form field has an autocomplete value that is not an autofill token"
);

const FIELDS: &[&str] = &[
    "name",
    "honorific-prefix",
    "given-name",
    "additional-name",
    "family-name",
    "honorific-suffix",
    "nickname",
    "email",
    "username",
    "new-password",
    "current-password",
    "one-time-code",
    "organization-title",
    "organization",
    "street-address",
    "address-line1",
    "address-line2",
    "address-line3",
    "address-level1",
    "address-level2",
    "address-level3",
    "address-level4",
    "country",
    "country-name",
    "postal-code",
    "cc-name",
    "cc-given-name",
    "cc-additional-name",
    "cc-family-name",
    "cc-number",
    "cc-exp",
    "cc-exp-month",
    "cc-exp-year",
    "cc-csc",
    "cc-type",
    "transaction-currency",
    "transaction-amount",
    "language",
    "bday",
    "bday-day",
    "bday-month",
    "bday-year",
    "sex",
    "url",
    "photo",
    "tel",
    "tel-country-code",
    "tel-national",
    "tel-area-code",
    "tel-local",
    "tel-local-prefix",
    "tel-local-suffix",
    "tel-extension",
    "impp",
];

const MODIFIERS: &[&str] = &["shipping", "billing", "home", "work", "mobile", "fax", "pager", "webauthn"];

fn valid(value: &str) -> bool {
    let words: Vec<&str> = value.split_ascii_whitespace().collect();
    match words.as_slice() {
        [] | ["on" | "off"] => true,
        _ => {
            words.iter().any(|w| FIELDS.contains(w))
                && words
                    .iter()
                    .all(|w| FIELDS.contains(w) || MODIFIERS.contains(w) || w.starts_with("section-"))
        }
    }
}

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if !matches!(element.name.as_str(), "input" | "select" | "textarea" | "form")
            || element.unknown("autocomplete")
        {
            continue;
        }
        let Some(value) = element.lower("autocomplete") else { continue };
        let ok =
            if element.name == "form" { matches!(value.as_str(), "on" | "off" | "") } else { valid(&value) };
        if !ok {
            at_attr(cx, &doc, element, "autocomplete", format!("`{value}` is not an autofill token"));
        }
    }
}
