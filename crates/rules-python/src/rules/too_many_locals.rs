use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_python::kind::{FUNCTION_DEF, IDENT};
use tx0_rule::{Context, Rule};

use crate::metrics::name_span;
use crate::scope::{BindingKind, ScopeKind, Scopes};

use super::info_with;

/// Each local variable is a piece of state a reader has to keep in mind. Counted are the
/// names a function binds in its own scope by assignment, `for`, `with`, `except`, `import`,
/// `def`, `class` or a pattern; parameters are not counted.
pub(crate) struct TooManyLocals(RuleInfo);

impl TooManyLocals {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "too-many-locals",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a function binds more local variables than the configured limit",
            &[("max", ParamValue::Integer(15), "the most local variables a function may bind")],
        ))
    }
}

impl Default for TooManyLocals {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TooManyLocals {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        let scopes = Scopes::of(cx);
        let mut counts: Vec<(tx0_syntax::NodeId, u32)> = Vec::new();
        for var in scopes.variables() {
            if var.scope.kind != ScopeKind::Function {
                continue;
            }
            if scopes.bindings(var).any(|b| b.kind == BindingKind::Parameter)
                || scopes.bindings(var).next().is_none()
            {
                continue;
            }
            let id = var.scope.node.id();
            match counts.iter_mut().find(|(n, _)| *n == id) {
                Some((_, count)) => *count += 1,
                None => counts.push((id, 1)),
            }
        }
        counts.sort_by_key(|(id, _)| *id);
        for (id, value) in counts {
            if i64::from(value) <= max {
                continue;
            }
            let function = cx.tree().node(id);
            if function.kind() != FUNCTION_DEF {
                continue;
            }
            let Some(span) = name_span(function) else { continue };
            let name = function
                .child_token(IDENT)
                .map_or(String::new(), |t| String::from_utf8_lossy(t.text()).into_owned());
            cx.report_span(
                span,
                crate::symbol(function),
                format!("`{name}` binds {value} local variables, more than {max}"),
            )
            .emit();
        }
    }
}
