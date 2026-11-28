use tx0_cpp::kind::{
    CASE_LABEL, DEFAULT_LABEL, ENUM_SPEC, ENUMERATOR, ENUMERATOR_LIST, NAME, QUALIFIED_NAME, SWITCH_STMT,
};

use crate::cxx::segments;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// When every label names an enumerator of one `enum class` and there is no `default`, the
/// values left out fall through the `switch` silently; a new enumerator added later is not
/// noticed either. Listing every enumerator, or a `default` that handles the rest, makes the
/// choice explicit.
pub(crate) struct SwitchMissesEnumerator(RuleInfo);

impl SwitchMissesEnumerator {
    pub(crate) fn new() -> Self {
        Self(info(
            "switch-misses-enumerator",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `switch` over a scoped enumeration of the file has no `default` and leaves out some of its enumerators",
        ))
    }
}

impl Default for SwitchMissesEnumerator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwitchMissesEnumerator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("enum class") && !cx.text().contains("enum struct") {
            return;
        }
        let enums: Vec<(&[u8], Vec<&[u8]>)> = cx
            .nodes_of(ENUM_SPEC)
            .filter(|e| {
                e.child_tokens()
                    .any(|t| t.kind() == tx0_cpp::kind::CLASS_KW || t.kind() == tx0_cpp::kind::STRUCT_KW)
            })
            .filter_map(|e| {
                let name = e.child(NAME)?.text();
                let list = e.child(ENUMERATOR_LIST)?;
                let values = list
                    .children()
                    .filter(|c| c.kind() == ENUMERATOR)
                    // An enumerator defined as another one, as `Last = Blue`, is an alias.
                    .filter(|c| c.children().last().is_none_or(|v| v.kind() != tx0_cpp::kind::NAME_REF))
                    .filter_map(|c| c.child(NAME))
                    .map(tx0_syntax::SyntaxNode::text)
                    .collect();
                Some((name, values))
            })
            .collect();
        if enums.is_empty() {
            return;
        }
        for statement in cx.nodes_of(SWITCH_STMT) {
            let Some(body) = statement.children().last() else { continue };
            // Labels of this switch, not of switches nested in it.
            let labels: Vec<_> = body
                .descendants()
                .filter(|n| n.kind() == CASE_LABEL || n.kind() == DEFAULT_LABEL)
                .filter(|n| n.ancestors().find(|a| a.kind() == SWITCH_STMT) == Some(statement))
                .collect();
            if labels.is_empty() || labels.iter().any(|l| l.kind() == DEFAULT_LABEL) {
                continue;
            }
            let mut named: Option<&[u8]> = None;
            let mut covered: Vec<&[u8]> = Vec::new();
            let mut plain = true;
            for label in &labels {
                let value = label.children().find(|c| c.kind() == QUALIFIED_NAME).and_then(segments);
                match value.as_deref() {
                    Some([.., owner, value]) if named.is_none_or(|n| n == *owner) => {
                        named = Some(owner);
                        covered.push(value);
                    }
                    _ => plain = false,
                }
            }
            let Some(owner) = named.filter(|_| plain) else { continue };
            let Some((_, values)) = enums.iter().find(|(n, _)| *n == owner) else { continue };
            let missing: Vec<String> = values
                .iter()
                .filter(|v| !covered.contains(v))
                .map(|v| String::from_utf8_lossy(v).into_owned())
                .collect();
            if missing.is_empty() {
                continue;
            }
            let owner = String::from_utf8_lossy(owner);
            cx.report(
                statement.children().next().unwrap_or(statement),
                format!("the `switch` over `{owner}` leaves out {}", missing.join(", ")),
            )
            .note("handle every enumerator, or add a `default`")
            .emit();
        }
    }
}
