use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use crate::naming::Style;

use super::info;

/// PEP 8 names modules in short `snake_case`, and a file whose name has a dash, a space or a
/// dot in it cannot be imported at all. The finding is placed on the first token of the file;
/// `__init__.py`, `__main__.py` and empty files are not checked.
///
/// Migrations that Django wrote are left alone.
pub(crate) struct ModuleNaming(RuleInfo);

impl ModuleNaming {
    pub(crate) fn new() -> Self {
        Self(info(
            "module-naming",
            Tier::All,
            Level::Note,
            &["style"],
            "a file's name is not a lowercase module name",
        ))
    }
}

impl Default for ModuleNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ModuleNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::django_migration(cx) {
            return;
        }
        let file = cx.path().rsplit('/').next().unwrap_or("");
        let Some(stem) = file.strip_suffix(".py") else { return };
        if stem == "__init__" || stem == "__main__" {
            return;
        }
        let importable = stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && !stem.starts_with(|c: char| c.is_ascii_digit());
        if importable && Style::Snake.matches(stem.as_bytes()) {
            return;
        }
        let Some(first) = cx.tree().root().tokens().find(|t| !t.text().is_empty()) else { return };
        let range = first.text_range();
        let why = if importable { "is not written in snake_case" } else { "cannot be imported as a module" };
        cx.report_span(
            Span::new(range.start, range.end),
            String::new(),
            format!("the file name `{file}` {why}"),
        )
        .emit();
    }
}
