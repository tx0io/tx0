use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_python::kind::{CLASS_DEF, IDENT};
use tx0_rule::{Context, Rule};

use crate::metrics::{Functions, name_span};

use super::info_with;

/// The complexity of a class is the sum of the cyclomatic complexities of the functions
/// defined in its body, as `complex-function` counts them. A class far above the limit
/// usually holds several responsibilities that could be split.
pub(crate) struct ComplexClass(RuleInfo);

impl ComplexClass {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "complex-class",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "the methods of a class together have more paths than the configured limit",
            &[("max", ParamValue::Integer(80), "the highest total cyclomatic complexity of a class")],
        ))
    }
}

impl Default for ComplexClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComplexClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        if cx.nodes_of(CLASS_DEF).next().is_none() {
            return;
        }
        let tree = cx.tree();
        // The total of the methods of each class, by the class's id: a function counts for
        // the nearest class around it.
        let mut totals: Vec<(tx0_syntax::NodeId, u32)> = Vec::new();
        for facts in Functions::of(cx).iter() {
            let def = tree.node(facts.def);
            if let Some(class) = def.ancestors().find(|a| a.kind() == CLASS_DEF) {
                totals.push((class.id(), facts.complexity));
            }
        }
        totals.sort_unstable_by_key(|(class, _)| *class);
        for class in cx.nodes_of(CLASS_DEF) {
            let start = totals.partition_point(|(c, _)| *c < class.id());
            let value: u32 =
                totals[start..].iter().take_while(|(c, _)| *c == class.id()).map(|(_, v)| v).sum();
            if i64::from(value) <= max {
                continue;
            }
            let span = name_span(class);
            let name = class
                .child_token(IDENT)
                .map_or(String::new(), |t| String::from_utf8_lossy(t.text()).into_owned());
            cx.report_span(
                span,
                crate::symbol(class),
                format!("the methods of `{name}` have a total complexity of {value}, more than {max}"),
            )
            .emit();
        }
    }
}
