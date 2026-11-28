use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::java::{ClassRef, JType, Java, Lookup};
use tx0_project::summary::flag;

use crate::summary::uses;
use crate::typed::{boxed, chain_declares, type_arg};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// `orders.contains(customer)` with a `List<Order>` and a `Customer` that is no `Order` is
/// always false: `contains`, `remove`, `indexOf`, `get` and `containsKey` take any `Object`, so
/// the compiler accepts a value that can never equal an element, and the lookup silently finds
/// nothing.
///
/// The receiver and the argument are typed across files: declared types of locals, fields of
/// any class of the project, return types of methods and their type arguments. Reported when
/// both types are known and no object can be an instance of both: two classes neither of which
/// extends the other, or an interface and a final class that does not implement it. Strings
/// and boxes against each other are left to the rule for one file. A class whose `equals` may
/// accept the other type is left alone: one of the project that defines `equals` and can name
/// the other type without an import or imports it.
pub(crate) struct LookupOfUnrelatedType(RuleInfo);

impl LookupOfUnrelatedType {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "lookup-of-unrelated-type",
                Tier::Default,
                Level::Warning,
                &["bug"],
                "a collection is searched for a value of a type unrelated to its elements or keys",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for LookupOfUnrelatedType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LookupOfUnrelatedType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for LookupOfUnrelatedType {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        let mut j = cx.java();
        for u in summary.uses.iter().filter(|u| u.kind == uses::LOOKUP) {
            let name = summary.str(u.name);
            let [recv, arg] = summary.use_args(u) else { continue };
            let receiver = j.expr(*recv);
            if !receiver.is_known() {
                continue;
            }
            let given = j.expr(*arg);
            if matches!(given, JType::Prim(_)) {
                // A primitive argument may select an overload that takes an index.
                continue;
            }
            let expected = match name {
                "contains" | "remove" | "indexOf" | "lastIndexOf" => {
                    type_arg(&mut j, &receiver, "java.util.Collection", 0)
                }
                "get" | "containsKey" => type_arg(&mut j, &receiver, "java.util.Map", 0),
                "containsValue" => type_arg(&mut j, &receiver, "java.util.Map", 1),
                _ => None,
            };
            let Some(expected) = expected else { continue };
            let given = boxed(&mut j, &given);
            let (Some(e), Some(g)) = (expected.class().cloned(), given.class().cloned()) else { continue };
            let simple = |q: &str| {
                q.starts_with("java.lang.")
                    && matches!(
                        q,
                        "java.lang.String"
                            | "java.lang.Integer"
                            | "java.lang.Long"
                            | "java.lang.Short"
                            | "java.lang.Byte"
                            | "java.lang.Character"
                            | "java.lang.Boolean"
                            | "java.lang.Double"
                            | "java.lang.Float"
                    )
            };
            let (eq, gq) = (j.qualified(&e), j.qualified(&g));
            if simple(&eq) && simple(&gq) {
                continue;
            }
            // The method must be the collection's own lookup, which takes an `Object`.
            let Some(method) = j.call(&receiver, name, std::slice::from_ref(&given)) else { continue };
            if !method.params.first().and_then(JType::class).is_some_and(|c| j.is(c, "java.lang.Object")) {
                continue;
            }
            if let Lookup::Unknown = j.methods(&receiver, name) {
                continue;
            }
            if !j.unrelated(&e, &g) || equals_may_accept(&mut j, &g, &e) || equals_may_accept(&mut j, &e, &g)
            {
                continue;
            }
            let (es, gs) = (j.simple_name(&e), j.simple_name(&g));
            j.cx()
                .report(
                    u.anchor,
                    format!("a `{gs}` can never equal an element of type `{es}`, so `{name}` finds nothing"),
                )
                .note("the lookup takes any object, so the compiler does not reject the wrong type")
                .emit();
        }
    }
}

/// Whether `p` is a class of the project that defines `equals` in a file that can name `q`:
/// `q` is in the same package or in `java.lang`, or the file imports it or its package.
fn equals_may_accept(j: &mut Java<'_, '_>, holder: &ClassRef, other: &ClassRef) -> bool {
    let ClassRef::Project(declaring) = j.canonical(holder) else { return false };
    if chain_declares(j, declaring, "equals", &["Object"]) == Some(false) {
        return false;
    }
    let qualified = j.qualified(other);
    let package = if let ClassRef::Project(id) = other {
        let summary = j.cx().summary_in(id.file);
        summary.str(summary.module).to_owned()
    } else {
        let parts: Vec<&str> = qualified.split('.').collect();
        let first_type = parts
            .iter()
            .position(|part| part.starts_with(|c: char| c.is_ascii_uppercase()))
            .unwrap_or(parts.len());
        parts[..first_type].join(".")
    };
    let nested = qualified.strip_prefix(&format!("{package}.")).unwrap_or(&qualified);
    let top = nested.split('.').next().unwrap_or(nested);
    let summary = j.cx().summary_in(declaring.file);
    if summary.str(summary.module) == package || package == "java.lang" {
        return true;
    }
    summary.imports.iter().any(|import| {
        let module = summary.str(import.module);
        module == qualified
            || module == format!("{package}.{top}")
            || (import.flags & flag::ON_DEMAND != 0 && module == package)
    })
}
