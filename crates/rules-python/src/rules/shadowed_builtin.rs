use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{BindingKind, ScopeKind, Scopes};

/// `list = load()`, `def filter(...)`: a variable named like a builtin hides it in its
/// scope, so a later `list(...)` there calls the value instead and fails, often far from
/// the assignment.
///
/// Reported are assignments, loop targets, `with` targets, functions, classes and imports
/// in module and function scopes. Class attributes, which do not hide anything outside the
/// class body, are left alone, and so are parameters, where names such as `id` and `type`
/// are common, and names of rarely called builtins such as `copyright` and `license`.
pub(crate) struct ShadowedBuiltin(RuleInfo);

impl ShadowedBuiltin {
    pub(crate) fn new() -> Self {
        Self(info(
            "shadowed-builtin",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a variable hides a builtin of the same name",
        ))
    }
}

impl Default for ShadowedBuiltin {
    fn default() -> Self {
        Self::new()
    }
}

const RARELY_CALLED: &[&[u8]] =
    &[b"copyright", b"credits", b"license", b"exit", b"quit", b"help", b"__doc__"];

impl Rule for ShadowedBuiltin {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for var in scopes.variables() {
            if !matches!(var.scope.kind, ScopeKind::Module | ScopeKind::Function) {
                continue;
            }
            if !crate::scope::is_builtin(var.name)
                || RARELY_CALLED.contains(&var.name)
                || var.name.starts_with(b"_")
            {
                continue;
            }
            let Some(binding) = scopes.bindings(var).find(|b| {
                matches!(
                    b.kind,
                    BindingKind::Assignment
                        | BindingKind::Loop
                        | BindingKind::With
                        | BindingKind::Function
                        | BindingKind::Class
                        | BindingKind::Import
                )
            }) else {
                continue;
            };
            found.push(binding.name);
        }
        found.sort_by_key(|t| t.id());
        for name in found {
            let shown = String::from_utf8_lossy(name.text()).into_owned();
            let range = name.text_range();
            cx.report_span(
                Span::new(range.start, range.end),
                crate::symbol(name.parent()),
                format!("`{shown}` hides the builtin of the same name in this scope"),
            )
            .emit();
        }
    }
}
