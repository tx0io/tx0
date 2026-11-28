use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{FIELD_DECL, IDENT, STRING};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::string_value;

/// `` name string `json:"name"` ``: `encoding/json`, `encoding/xml` and the YAML packages
/// see only exported fields, so a tag on a field whose name starts with a lower-case
/// letter is never read, and the field is neither written nor filled. The field was meant
/// to be exported.
///
/// Reported are named fields whose name starts with a lower-case letter and whose tag has
/// a `json`, `xml`, `yaml` or `toml` key with a value other than `-`.
pub(crate) struct TagOnUnexportedField(RuleInfo);

impl TagOnUnexportedField {
    pub(crate) fn new() -> Self {
        Self(info(
            "tag-on-unexported-field",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an unexported field has an encoding tag, which the encoders never read",
        ))
    }
}

impl Default for TagOnUnexportedField {
    fn default() -> Self {
        Self::new()
    }
}

/// The value of a key of a struct tag, if the tag has the key.
fn tag_value<'t>(tag: &'t [u8], key: &[u8]) -> Option<&'t [u8]> {
    let mut rest = tag;
    loop {
        rest = rest.trim_ascii_start();
        let colon = rest.iter().position(|&b| b == b':')?;
        let name = &rest[..colon];
        let after = rest.get(colon + 1..)?;
        let value = after.strip_prefix(b"\"")?;
        let end = value.iter().position(|&b| b == b'"')?;
        if name == key {
            return Some(&value[..end]);
        }
        rest = &value[end + 1..];
    }
}

impl Rule for TagOnUnexportedField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !["json:", "xml:", "yaml:", "toml:"].iter().any(|k| text.contains(k)) {
            return;
        }
        for field in cx.nodes_of(FIELD_DECL) {
            let Some(tag) = field.child_token(STRING).and_then(|t| string_value(t.text())) else { continue };
            let names: Vec<_> = field.child_tokens().filter(|t| t.kind() == IDENT).collect();
            let [name] = names[..] else { continue };
            if !name.text().first().is_some_and(u8::is_ascii_lowercase) {
                continue;
            }
            let key = [&b"json"[..], b"xml", b"yaml", b"toml"]
                .into_iter()
                .find(|k| tag_value(&tag, k).is_some_and(|v| v != b"-"));
            if let Some(key) = key {
                let range = name.text_range();
                cx.report_span(
                    tx0_diagnostics::Span::new(range.start, range.end),
                    crate::symbol(field),
                    format!(
                        "`{}` is unexported, so its `{}` tag is never read",
                        String::from_utf8_lossy(name.text()),
                        String::from_utf8_lossy(key)
                    ),
                )
                .note("export the field, or drop the tag")
                .emit();
            }
        }
    }
}
