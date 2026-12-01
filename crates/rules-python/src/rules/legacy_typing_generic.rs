use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ATTRIBUTE_EXPR, NAME};
use tx0_rule::{Context, ProjectFile, Rule, Triggers};

use crate::api::qualified;
use crate::scope::Scopes;

use super::info;

/// Since Python 3.9 the builtin collections take type parameters themselves: `list[int]`,
/// `dict[str, int]`, `tuple[int, ...]`, `set[str]`, `frozenset[str]` and `type[C]`.
/// `typing.List` and the other aliases are deprecated duplicates. Reported are those aliases
/// from `typing` in annotations; stubs keep their style.
///
/// Reported only where the project requires Python 3.9 or later, or the module postpones
/// its annotations.
pub(crate) struct LegacyTypingGeneric(RuleInfo);

impl LegacyTypingGeneric {
    pub(crate) fn new() -> Self {
        Self(info(
            "legacy-typing-generic",
            Tier::All,
            Level::Note,
            &["style"],
            "an annotation uses `typing.List`, `Dict` or another alias where the builtin type takes parameters",
        ))
    }
}

impl Default for LegacyTypingGeneric {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LegacyTypingGeneric {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PYTHON_PROJECT)
    }

    fn triggers(&self) -> Triggers {
        Triggers::ALWAYS.text(&["typing"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::naming::is_stub(cx.path()) || !cx.text_has("typing") {
            return;
        }
        if !crate::version::at_least(cx, 9) && !crate::version::postponed_annotations(cx) {
            return;
        }
        let mut scopes = None;
        let mut found = Vec::new();
        for kind in [NAME, ATTRIBUTE_EXPR] {
            for node in cx.nodes_of(kind) {
                let text = node.text();
                let last = text.rsplit(|&b| b == b'.').next().unwrap_or(text);
                let builtin = match last {
                    b"List" => "list",
                    b"Dict" => "dict",
                    b"Tuple" => "tuple",
                    b"Set" => "set",
                    b"FrozenSet" => "frozenset",
                    b"Type" => "type",
                    _ => continue,
                };
                if node.parent().is_some_and(|p| p.kind() == ATTRIBUTE_EXPR)
                    || !crate::naming::in_annotation(node)
                {
                    continue;
                }
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                if qualified(scopes, node)
                    .is_some_and(|p| p.strip_prefix("typing.").is_some_and(|rest| rest.as_bytes() == last))
                {
                    found.push((node, builtin));
                }
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, builtin) in found {
            let text = cx.text_of(node).to_owned();
            cx.report(node, format!("`{text}` is a deprecated alias of `{builtin}`")).emit();
        }
    }
}
