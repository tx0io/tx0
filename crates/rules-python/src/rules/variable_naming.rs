use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use crate::naming::{Style, ignored};
use crate::scope::{BindingKind, ScopeKind, Scopes};

use super::info_with;

/// Local variables are written in `snake_case` by PEP 8. Checked are the names a function
/// binds by assignment, `for`, `with` and `except`, once each, where they are first bound.
/// Names of one or two characters, such as `X` or `df`, are often taken from mathematics and
/// are left alone.
///
/// The style is set by the `style` parameter: `snake_case`, `PascalCase`, `camelCase`,
/// `UPPER_CASE`, or `any` to accept every name. Leading and trailing underscores are not part
/// of the style, and names with letters outside ASCII are not judged. Names that match one of
/// the `ignore` patterns, where `*` stands for any text, are left alone. Stubs are not checked,
/// since their names are those of the code they describe.
///
/// Migrations that Django wrote are left alone.
pub(crate) struct VariableNaming(RuleInfo);

impl VariableNaming {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "variable-naming",
            Tier::All,
            Level::Note,
            &["style"],
            "a local variable's name does not follow the configured case style",
            &[
                (
                    "style",
                    ParamValue::String("snake_case".to_owned()),
                    "the case style names follow: snake_case, PascalCase, camelCase, UPPER_CASE or any",
                ),
                ("ignore", ParamValue::List(vec![]), "names or patterns with `*` that are not checked"),
            ],
        ))
    }
}

impl Default for VariableNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VariableNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::django_migration(cx) {
            return;
        }
        if crate::naming::is_stub(cx.path()) {
            return;
        }
        let Some(style) = Style::parse(cx.string("style")) else { return };
        let ignore = cx.list("ignore");
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for var in scopes.variables() {
            if var.scope.kind != ScopeKind::Function || var.name.len() <= 2 {
                continue;
            }
            if style.matches(var.name) || ignored(var.name, ignore) {
                continue;
            }
            let mut bindings = scopes.bindings(var);
            let Some(first) = bindings.next() else { continue };
            let local = [BindingKind::Assignment, BindingKind::Loop, BindingKind::With, BindingKind::Except];
            if !local.contains(&first.kind) || scopes.bindings(var).any(|b| !local.contains(&b.kind)) {
                continue;
            }
            found.push((first.name, first.node));
        }
        found.sort_by_key(|(name, _)| name.id());
        for (name, node) in found {
            let text = String::from_utf8_lossy(name.text()).into_owned();
            let range = name.text_range();
            cx.report_span(
                Span::new(range.start, range.end),
                crate::symbol(node),
                format!("the variable `{text}` is not written in {}", style.as_str()),
            )
            .emit();
        }
    }
}
