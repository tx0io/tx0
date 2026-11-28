use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{a11y, info};

/// Browsers fill in forms from the `autocomplete` tokens of HTML, such as `email`,
/// `given-name` or `current-password`, which also let assistive technology tell users what a
/// field asks for. A token they do not know makes them ignore the attribute.
///
/// Reported are literal `autoComplete` values of `<input>`, `<select>` and `<textarea>` that
/// are not `on` or `off` and do not end with a field name of the HTML standard, optionally
/// after a `section-` token, `shipping` or `billing`, a contact kind, and followed by
/// `webauthn`.
pub(crate) struct UnknownAutocompleteToken(RuleInfo);

impl UnknownAutocompleteToken {
    pub(crate) fn new() -> Self {
        Self(info(
            "unknown-autocomplete-token",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an `autoComplete` attribute names a value that browsers do not know",
        ))
    }
}

impl Default for UnknownAutocompleteToken {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnknownAutocompleteToken {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for tag in a11y::tags(cx) {
            if !matches!(tag.name.as_str(), "input" | "select" | "textarea") {
                continue;
            }
            let (Some(attr), Some(value)) = (tag.attribute("autoComplete"), tag.text("autoComplete")) else {
                continue;
            };
            if !valid(&value.to_ascii_lowercase()) {
                cx.report(attr, format!("\"{value}\" is not an autocomplete value that browsers know"))
                    .emit();
            }
        }
    }
}

/// The field names of the autofill tokens of HTML.
const FIELDS: &[&str] = &[
    "name",
    "honorific-prefix",
    "given-name",
    "additional-name",
    "family-name",
    "honorific-suffix",
    "nickname",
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
    "address-level4",
    "address-level3",
    "address-level2",
    "address-level1",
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
    "email",
    "impp",
];

/// Whether a value is a valid list of autofill tokens.
fn valid(value: &str) -> bool {
    let mut tokens: Vec<&str> = value.split_ascii_whitespace().collect();
    if tokens.is_empty() {
        return true;
    }
    if tokens == ["on"] || tokens == ["off"] {
        return true;
    }
    if tokens.last() == Some(&"webauthn") {
        tokens.pop();
    }
    let Some(field) = tokens.pop() else { return false };
    if !FIELDS.contains(&field) {
        return false;
    }
    let mut rest = tokens.into_iter().peekable();
    if rest.peek().is_some_and(|t| t.starts_with("section-")) {
        rest.next();
    }
    if rest.peek().is_some_and(|t| *t == "shipping" || *t == "billing") {
        rest.next();
    }
    if rest.peek().is_some_and(|t| matches!(*t, "home" | "work" | "mobile" | "fax" | "pager")) {
        rest.next();
    }
    rest.next().is_none()
}
