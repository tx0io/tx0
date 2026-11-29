use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::ecma::TsType;

use crate::summary::uses;
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// `await config.load()` where `load` is declared to return a `Config`, not a promise, waits
/// for nothing: the value is passed through, and a reader is led to believe the call is
/// asynchronous. Often the declaration lost its `async`, or the wrong function is called.
///
/// The operand is typed from declarations across modules: annotated variables and parameters,
/// declared return types of imported functions and of methods of interfaces and classes, and
/// `async` functions. Reported when every part of the type is known and none has a `then`
/// member; `any`, `unknown` and type parameters are unknown.
pub(crate) struct AwaitDeclaredNonPromise(RuleInfo);

impl AwaitDeclaredNonPromise {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "await-of-non-thenable-type",
                Tier::Recommended,
                Level::Warning,
                &["bug"],
                "`await` is applied to a value whose declared type is not a promise",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for AwaitDeclaredNonPromise {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AwaitDeclaredNonPromise {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for AwaitDeclaredNonPromise {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        let mut ts = cx.ecma();
        for u in summary.uses.iter().filter(|u| u.kind == uses::AWAIT) {
            let [e] = summary.use_args(u) else { continue };
            let ty = ts.expr(*e);
            if ty.has_unknown() || matches!(ty, TsType::Unknown) {
                continue;
            }
            if ts.thenable(&ty) != Some(false) {
                continue;
            }
            let shown = describe(&ty);
            ts.cx()
                .report(
                    u.anchor,
                    format!("this value is declared as {shown}, not a promise, so `await` waits for nothing"),
                )
                .emit();
        }
    }
}

/// A short description of a declared type for messages.
pub(super) fn describe(t: &TsType) -> String {
    use tx0_project::ecma::TsPrim;
    match t {
        TsType::Prim(p) | TsType::Literal(p) => {
            let name = match p {
                TsPrim::String => "string",
                TsPrim::Number => "number",
                TsPrim::Boolean => "boolean",
                TsPrim::Bigint => "bigint",
                TsPrim::Symbol => "symbol",
                TsPrim::Undefined => "undefined",
                TsPrim::Null => "null",
                TsPrim::Void => "void",
                TsPrim::Never => "never",
                TsPrim::Object => "object",
            };
            format!("`{name}`")
        }
        TsType::Array(_) => "an array".to_owned(),
        TsType::Function(_) => "a function".to_owned(),
        TsType::Global(n, _) => format!("`{n}`"),
        TsType::Decl(..) => "an object type".to_owned(),
        TsType::Union(_) => "a union of non-promise types".to_owned(),
        TsType::Unknown => "an unknown type".to_owned(),
    }
}
