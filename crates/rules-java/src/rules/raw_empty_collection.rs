use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_java::kind::FIELD_ACCESS;
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;
use crate::scope::Scopes;
use crate::types::names_class;

/// `Collections.EMPTY_LIST`, `EMPTY_SET` and `EMPTY_MAP` are raw types: whatever they are
/// assigned to gets no type checks, and the compiler warns about it. `Collections.emptyList()`
/// and its siblings return the same shared objects with the right type. The fix calls the
/// method; it is unsafe because type inference may pick a different type in some contexts.
pub(crate) struct RawEmptyCollection(RuleInfo);

impl RawEmptyCollection {
    pub(crate) fn new() -> Self {
        Self(info(
            "raw-empty-collection",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an empty collection constant of raw type is used instead of its typed factory method",
        ))
    }
}

impl Default for RawEmptyCollection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RawEmptyCollection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FIELD_ACCESS])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for access in cx.nodes_of(FIELD_ACCESS) {
            let Some(name) = access.last_token() else { continue };
            let method = match name.text() {
                b"EMPTY_LIST" => "emptyList",
                b"EMPTY_SET" => "emptySet",
                b"EMPTY_MAP" => "emptyMap",
                _ => continue,
            };
            let Some(owner) = access.first_child() else { continue };
            if names_class(&scopes, owner, "java.util.Collections") {
                found.push((access, owner, method, String::from_utf8_lossy(name.text()).into_owned()));
            }
        }
        for (access, owner, method, constant) in found {
            let replacement = format!("{}.{method}()", cx.text_of(owner));
            cx.report(access, format!("`Collections.{constant}` has a raw type"))
                .fix(
                    Applicability::Unsafe,
                    format!("call `Collections.{method}()`"),
                    vec![replace(access, replacement)],
                )
                .emit();
        }
    }
}
