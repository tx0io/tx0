use tx0_c::kind::{FUNCTION_DEF, INIT_DECLARATOR, PARAM, TRANSLATION_UNIT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{DeclKind, Scopes};

/// `static int count; ... void f(void) { int count = 0; ... }`: inside the function the
/// name means the local, and code moved in or out of it silently changes which variable
/// it reads or writes.
pub(crate) struct LocalHidesGlobal(RuleInfo);

impl LocalHidesGlobal {
    pub(crate) fn new() -> Self {
        Self(info(
            "local-hides-global",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a local variable or parameter has the name of a variable or function declared at file scope",
        ))
    }
}

impl Default for LocalHidesGlobal {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LocalHidesGlobal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut globals: Vec<&[u8]> = scopes
            .declarations()
            .filter(|d| matches!(d.kind, DeclKind::Global | DeclKind::Function) && d.certain())
            .filter(|d| d.node.ancestors().all(|a| a.kind() != FUNCTION_DEF) || d.kind == DeclKind::Function)
            .filter(|d| {
                d.node.parent().is_some_and(|p| {
                    p.kind() == TRANSLATION_UNIT || p.parent().is_some_and(|g| g.kind() == TRANSLATION_UNIT)
                })
            })
            .map(|d| d.name.text())
            .collect();
        if globals.is_empty() {
            return;
        }
        globals.sort_unstable();
        globals.dedup();
        let mut found: Vec<_> = scopes
            .declarations()
            .filter(|d| matches!(d.kind, DeclKind::Local | DeclKind::StaticLocal | DeclKind::Parameter))
            .filter(|d| d.node.kind() == INIT_DECLARATOR || d.node.kind() == PARAM)
            .filter(|d| d.node.ancestors().any(|a| a.kind() == FUNCTION_DEF))
            .filter(|d| globals.binary_search(&d.name.text()).is_ok())
            .collect();
        found.sort_by_key(|d| d.name.text_range().start);
        for decl in found {
            let name = crate::facts::name_of(decl.name);
            let what = if decl.kind == DeclKind::Parameter { "parameter" } else { "local variable" };
            let range = decl.name.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(decl.node),
                format!("the {what} `{name}` hides a declaration at file scope"),
            )
            .emit();
        }
    }
}
