use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{FIELD_DECL, IDENT, STRING, STRUCT_TYPE, TYPE_NAME, TYPE_SPEC};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::string_value;

/// `` Created time.Time `json:"created,omitempty"` ``: `encoding/json` omits a field with
/// `omitempty` only when it is false, 0, nil or empty, and a struct value is never any of
/// those, so the field is always written, zero time included. A pointer, or the option
/// `omitzero` of Go 1.24, leaves out the zero value.
///
/// Reported are fields whose `json` tag has the option `omitempty` and whose type is
/// `time.Time` or a struct type declared in the file, written without a pointer.
pub(crate) struct OmitemptyOnStruct(RuleInfo);

impl OmitemptyOnStruct {
    pub(crate) fn new() -> Self {
        Self(info(
            "omitempty-on-struct",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a struct field is tagged `omitempty`, which never omits a struct value",
        ))
    }
}

impl Default for OmitemptyOnStruct {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OmitemptyOnStruct {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("omitempty") {
            return;
        }
        let scopes = Scopes::of(cx);
        let structs: Vec<&[u8]> = cx
            .nodes_of(TYPE_SPEC)
            .filter(|s| s.children().any(|c| c.kind() == STRUCT_TYPE))
            .filter_map(|s| s.child_token(IDENT).map(tx0_syntax::SyntaxToken::text))
            .collect();
        for field in cx.nodes_of(FIELD_DECL) {
            let Some(tag) = field.child_token(STRING).and_then(|t| string_value(t.text())) else { continue };
            let Some(json) = json_options(&tag) else { continue };
            if !json.split(|&b| b == b',').skip(1).any(|o| o == b"omitempty") {
                continue;
            }
            let Some(ty) = field.children().find(|c| c.kind() == TYPE_NAME) else { continue };
            let struct_value = scopes.imported(ty) == Some((b"time", b"Time"))
                || (ty.child_tokens().filter(|t| t.kind() == IDENT).count() == 1
                    && structs.contains(&ty.text()));
            if struct_value {
                cx.report(ty, format!("`omitempty` never omits a `{}`", cx.text_of(ty)))
                    .note("use a pointer, or `omitzero` from Go 1.24")
                    .emit();
            }
        }
    }
}

/// The value of the `json` key of a struct tag.
fn json_options(tag: &[u8]) -> Option<&[u8]> {
    let at = tag.windows(6).position(|w| w == b"json:\"")?;
    if at > 0 && tag[at - 1] != b' ' {
        return None;
    }
    let rest = &tag[at + 6..];
    let end = rest.iter().position(|&b| b == b'"')?;
    Some(&rest[..end])
}
