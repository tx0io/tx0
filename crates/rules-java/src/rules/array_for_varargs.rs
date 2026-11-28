use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::Applicability;
use tx0_java::kind::{ARRAY_INIT, ARRAY_TYPE, CLASS_TYPE, NEW_ARRAY_EXPR};
use tx0_rule::replace;

use super::support::calls_named;
use crate::syntax::unparen;

/// `Arrays.asList(new String[] {"a", "b"})` and `String.format(f, new Object[] {x, y})`
/// spell out the array that a varargs parameter would make from `"a", "b"` or `x, y`.
///
/// Reported is an array creation with an initializer of a class type as the last argument
/// of `Arrays.asList`, `String.format`, `formatted`, `printf`, `MessageFormat.format`,
/// `Path.of` or `Paths.get`, in the position of their variable arguments. The fix writes the
/// elements; it is a suggestion, as it can change which overload is picked.
pub(crate) struct ArrayForVarargs(RuleInfo);

impl ArrayForVarargs {
    pub(crate) fn new() -> Self {
        Self(info(
            "array-for-varargs",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an array is created by hand to pass as the variable arguments of a JDK method, which builds it from the values themselves",
        ))
    }
}

impl Default for ArrayForVarargs {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArrayForVarargs {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (_, call) in calls_named(cx, &["asList", "format", "formatted", "printf", "of", "get"]) {
            let receiver = call.receiver.map(tx0_syntax::SyntaxNode::text).unwrap_or_default();
            let position = match String::from_utf8_lossy(call.name.text()).as_ref() {
                "asList" if receiver == b"Arrays" => 0,
                "format" if receiver == b"String" || receiver == b"MessageFormat" => 1,
                "printf" => 1,
                "formatted" => 0,
                "of" if receiver == b"Path" => 1,
                "get" if receiver == b"Paths" => 1,
                _ => continue,
            };
            if call.arg_count() != position + 1 {
                continue;
            }
            let Some(last) = call.arguments().last().map(unparen).filter(|a| a.kind() == NEW_ARRAY_EXPR)
            else {
                continue;
            };
            let Some(init) = last.child(ARRAY_INIT) else { continue };
            let class_elements = last
                .child(ARRAY_TYPE)
                .and_then(tx0_syntax::SyntaxNode::first_child)
                .is_some_and(|t| t.kind() == CLASS_TYPE);
            if class_elements && init.first_child().is_some() {
                found.push((last, init));
            }
        }
        for (array, init) in found {
            let elements: Vec<String> = init.children().map(|e| cx.text_of(e).to_owned()).collect();
            cx.report(array, "this array only spells out the variable arguments")
                .fix(Applicability::Unsafe, "pass the elements", vec![replace(array, elements.join(", "))])
                .emit();
        }
    }
}
