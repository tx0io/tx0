use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, shape};
use crate::scope::{BindingKind, Scopes};

/// `undefined`, `NaN` and `Infinity` are global values that every reader takes at face
/// value, and `eval` and `arguments` have special meaning to the language. A local
/// declaration with one of these names makes `x === undefined` or `eval(code)` mean
/// something else in its scope, and is an error in strict code for `eval` and
/// `arguments`.
///
/// Every declaration counts: variables, functions, classes, parameters, `catch`
/// parameters and imports. Types, which live apart from values, do not, and declaration
/// files, which describe the environment, are left alone.
pub(crate) struct RestrictedNameShadowed(RuleInfo);

impl RestrictedNameShadowed {
    pub(crate) fn new() -> Self {
        Self(info(
            "restricted-name-shadowed",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a declaration hides `undefined`, `NaN`, `Infinity`, `eval` or `arguments`",
        ))
    }
}

impl Default for RestrictedNameShadowed {
    fn default() -> Self {
        Self::new()
    }
}

const RESTRICTED: [&[u8]; 5] = [b"undefined", b"NaN", b"Infinity", b"eval", b"arguments"];

impl Rule for RestrictedNameShadowed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Declaration files describe the environment, where these names are defined.
        if cx.path().ends_with(".d.ts") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for var in scopes.variables().filter(|v| RESTRICTED.contains(&v.name)) {
            found.extend(scopes.bindings(var).filter(|b| is_value(b.kind)).map(|b| b.name));
        }
        found.sort_by_key(|t| t.text_range().start);
        for name in found {
            let message =
                format!("this declaration hides the global `{}`", String::from_utf8_lossy(name.text()));
            cx.report_span(shape::span_of(name), crate::symbol(name.parent()), message).emit();
        }
    }
}

fn is_value(kind: BindingKind) -> bool {
    !matches!(
        kind,
        BindingKind::TypeImport
            | BindingKind::Interface
            | BindingKind::TypeAlias
            | BindingKind::TypeParameter
    )
}
