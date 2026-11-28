use tx0_diagnostics::Applicability;
use tx0_rule::{Context, replace};

use crate::syntax::calls;

rule! {
    /// `get_class()` and `get_parent_class()` without an argument in a class: PHP 8.3
    /// deprecates the forms without an argument. `get_class()` names the class the code
    /// is written in, which `self::class` says directly; the fix writes it.
    /// `get_parent_class()` becomes `parent::class` where the class has a parent.
    ClassNameWithoutArgument,
    "class-name-without-argument",
    Recommended,
    Warning,
    ["maintainability"],
    "`get_class` or `get_parent_class` is called without an argument",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("_class()") {
        return;
    }
    let found: Vec<_> = calls(cx)
        .filter(|c| matches!(c.name(), "get_class" | "get_parent_class") && c.arg_count() == 0)
        .map(|c| (c.node, c.name().to_owned()))
        .collect();
    for (node, name) in found {
        let report = cx.report(node, format!("`{name}()` without an argument is deprecated since PHP 8.3"));
        if name == "get_class" {
            report.fix(Applicability::Safe, "use `self::class`", vec![replace(node, "self::class")]).emit();
        } else {
            report.note("use `parent::class`, or `get_parent_class($this)`").emit();
        }
    }
}
