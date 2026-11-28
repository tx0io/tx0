use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::summary::{MemberKind, TypeKind, flag};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// An interface with one abstract method over its own type parameters, such as
/// `interface Mapper<A, B> { B map(A a); }`, is `Function<A, B>` under another name. Code that
/// uses it cannot take method references to the standard compositions (`andThen`, `compose`),
/// and readers have one more type to learn. Reported for interfaces without supertypes, without
/// other members, whose single method takes and returns only its type parameters and
/// `void` or `boolean`.
pub(crate) struct ReinventedFunctionalInterface(RuleInfo);

impl ReinventedFunctionalInterface {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "interface-mirrors-java-util-function",
                Tier::Strict,
                Level::Note,
                &["smell"],
                "an interface has the shape of a functional interface of `java.util.function`",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for ReinventedFunctionalInterface {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReinventedFunctionalInterface {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for ReinventedFunctionalInterface {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        for (decl, ty) in (0u32..).zip(&summary.types) {
            if ty.kind != TypeKind::Interface
                || !summary.supers_of(ty).is_empty()
                || summary.has(flag::INCOMPLETE)
            {
                continue;
            }
            let members = summary.members_of(ty);
            let [m] = members else { continue };
            if m.kind != MemberKind::Method || m.flags & (flag::DEFAULT | flag::STATIC) != 0 {
                continue;
            }
            let tparams: Vec<&str> = summary.tparams_of(ty).collect();
            let var = |text: &str| text.strip_prefix('\'').filter(|v| tparams.contains(v)).map(str::to_owned);
            let params: Vec<Option<String>> =
                summary.params_of(m).iter().map(|p| var(summary.str(*p))).collect();
            if params.iter().any(Option::is_none) {
                continue;
            }
            let params: Vec<String> = params.into_iter().flatten().collect();
            let ret_text = summary.str(m.ty);
            let ret = var(ret_text);
            let distinct =
                |v: &[String]| v.iter().collect::<std::collections::BTreeSet<_>>().len() == v.len();
            let standard = match (params.len(), ret_text, &ret) {
                (0, _, Some(_)) => "Supplier",
                (0, "void", None) => "Runnable",
                (1, "void", None) => "Consumer",
                (1, "boolean", None) => "Predicate",
                (1, _, Some(r)) if *r == params[0] => "UnaryOperator",
                (1, _, Some(_)) => "Function",
                (2, "void", None) if distinct(&params) => "BiConsumer",
                (2, "boolean", None) if distinct(&params) => "BiPredicate",
                (2, _, Some(r)) if params[0] == params[1] && *r == params[0] => "BinaryOperator",
                (2, _, Some(r)) if distinct(&params) && !params.contains(r) => "BiFunction",
                _ => continue,
            };
            if tparams.len() != params.len() + usize::from(ret.as_ref().is_some_and(|r| !params.contains(r)))
            {
                continue;
            }
            let name = summary.nested_name(decl);
            cx.report(ty.anchor, format!("`{name}` has the shape of `java.util.function.{standard}`"))
                .note("the standard interface brings its compositions and is known to every reader")
                .emit();
        }
    }
}
