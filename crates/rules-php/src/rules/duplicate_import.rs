use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::imports::imports;
use super::info;

/// The same name imported twice with `use`: the second import adds nothing, and if it
/// gives a different alias, the file refers to one class by two names.
pub(crate) struct DuplicateImport(RuleInfo);

impl DuplicateImport {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-import",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a name is imported twice with `use`",
        ))
    }
}

impl Rule for DuplicateImport {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let all = imports(cx);
        for (i, later) in all.iter().enumerate() {
            let Some(first) = all[..i].iter().find(|e| {
                e.kind == later.kind && e.target == later.target && e.alias.eq_ignore_ascii_case(&later.alias)
            }) else {
                continue;
            };
            let name = later.target.clone();
            cx.report(later.item, format!("`{name}` is already imported"))
                .label(first.item, "first imported here")
                .emit();
        }
    }
}
