use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::ecma::{TsPrim, TsType};

use super::await_declared_non_promise::describe;
use crate::summary::uses;
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// `user.id === order.userId` where one is declared `string` and the other `number` is always
/// false with `===`, and with `==` it compares by conversion, which is rarely what was meant.
/// Declared types are resolved across modules. Reported when both sides are fully known and
/// share no kind of value (strings, numbers, booleans, bigints, symbols, objects), with
/// `null` and `undefined` set aside; enums and `any` are left alone.
pub(crate) struct UnrelatedDeclaredComparison(RuleInfo);

impl UnrelatedDeclaredComparison {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "comparison-of-unrelated-declared-types",
                Tier::Default,
                Level::Warning,
                &["bug"],
                "`===` or `==` compares values whose declared types have nothing in common",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for UnrelatedDeclaredComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnrelatedDeclaredComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for UnrelatedDeclaredComparison {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        let mut ts = cx.ecma();
        for u in summary.uses.iter().filter(|u| u.kind == uses::COMPARE) {
            let [l, r] = summary.use_args(u) else { continue };
            let (lt, rt) = (ts.expr(*l), ts.expr(*r));
            let (Some(a), Some(b)) = (kinds(&mut ts, &lt), kinds(&mut ts, &rt)) else { continue };
            if a == 0 || b == 0 || a & b != 0 {
                continue;
            }
            let op = summary.str(u.name);
            let (ls, rs) = (describe(&lt.non_null()), describe(&rt.non_null()));
            ts.cx()
                .report(u.anchor, format!("`{op}` compares {ls} with {rs}, which are never the same value"))
                .emit();
        }
    }
}

/// The kinds of values a type has, as bits: string, number, boolean, bigint, symbol,
/// object. `null` and `undefined` are left out. `None` when unknown or an enum.
fn kinds(ts: &mut tx0_project::ecma::Ecma<'_, '_>, t: &TsType) -> Option<u8> {
    let mut bits = 0u8;
    for p in t.parts() {
        bits |= match p {
            TsType::Prim(TsPrim::String) | TsType::Literal(TsPrim::String) => 1,
            TsType::Prim(TsPrim::Number) | TsType::Literal(TsPrim::Number) => 2,
            TsType::Prim(TsPrim::Boolean) | TsType::Literal(TsPrim::Boolean) => 4,
            TsType::Prim(TsPrim::Bigint) => 8,
            TsType::Prim(TsPrim::Symbol) => 16,
            TsType::Prim(TsPrim::Undefined | TsPrim::Null | TsPrim::Void | TsPrim::Never) => 0,
            TsType::Array(_) | TsType::Function(_) => 32,
            TsType::Global(n, _)
                if matches!(
                    &**n,
                    "Promise" | "Map" | "Set" | "Date" | "RegExp" | "Error" | "WeakMap" | "WeakSet"
                ) =>
            {
                32
            }
            TsType::Decl(id, _) => {
                let (_, d) = ts.cx().decl(*id);
                if !matches!(
                    d.kind,
                    tx0_project::summary::TypeKind::Interface | tx0_project::summary::TypeKind::Class
                ) {
                    return None;
                }
                32
            }
            _ => return None,
        };
    }
    Some(bits)
}
