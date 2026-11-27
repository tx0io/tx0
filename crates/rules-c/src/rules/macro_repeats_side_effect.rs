use tx0_c::kind::{ALIGNOF_EXPR, BUILTIN_EXPR, GENERIC_SELECTION, SIZEOF_EXPR, TYPEOF_SPEC};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::unit::{covering, expanded};

/// `MAX(i++, n)` where `MAX` uses its argument twice: the increment, decrement or
/// assignment written once in the argument runs as often as the macro's expansion
/// evaluates the argument, and in an unsequenced expansion the behaviour is undefined.
///
/// ```c
/// #define SQUARE(x) ((x) * (x))
/// area = SQUARE(side++);   // side is incremented twice
/// ```
///
/// The rule needs the translation-unit view of the file, so it knows the macros of the
/// headers too. It reports an operator with a side effect that is written once in the
/// file and that the expansion puts in place at least twice where it is evaluated; a copy
/// inside `sizeof`, `typeof`, `_Alignof`, a builtin that takes types or the controlling
/// expression of `_Generic` is not evaluated, as in macros written to evaluate their
/// argument once.
pub(crate) struct MacroRepeatsSideEffect(RuleInfo);

impl MacroRepeatsSideEffect {
    pub(crate) fn new() -> Self {
        Self(info(
            "macro-repeats-side-effect",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an argument with a side effect is evaluated more than once by the macro it is given to",
        ))
    }
}

impl Default for MacroRepeatsSideEffect {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MacroRepeatsSideEffect {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let Some(view) = expanded(cx) else { return };
        let unevaluated = [SIZEOF_EXPR, TYPEOF_SPEC, ALIGNOF_EXPR, BUILTIN_EXPR, GENERIC_SELECTION];
        let mut found = Vec::new();
        for repeated in &view.view.repeated {
            let copies: Vec<u32> = repeated
                .tokens
                .iter()
                .filter_map(|&t| view.token_start(t))
                .filter(|&start| {
                    covering(view.tree().root(), start, start + 1).is_some_and(|node| {
                        !std::iter::once(node).chain(node.ancestors()).any(|a| {
                            unevaluated.contains(&a.kind())
                                // The first operand of `_Generic` is not evaluated either.
                                || a.parent().is_some_and(|p| {
                                    p.kind() == GENERIC_SELECTION && p.first_child() == Some(a)
                                })
                        })
                    })
                })
                .collect();
            let (start, end) = repeated.origin;
            // A macro of the file defined with the operator in its body is not given it.
            let in_definition = covering(cx.tree().root(), start, end).is_some_and(|n| {
                std::iter::once(n).chain(n.ancestors()).any(|a| a.kind() == tx0_c::kind::DEFINE_DIRECTIVE)
            });
            if in_definition {
                continue;
            }
            if let [first, _, ..] = copies.as_slice() {
                let operator = cx.text().get(start as usize..end as usize).unwrap_or("").to_owned();
                found.push((*first, repeated.macro_name.clone(), operator, copies.len()));
            }
        }
        for (copy, name, operator, count) in found {
            let message = format!("`{name}` evaluates this `{operator}` {count} times");
            if let Some(report) = view.report_range(cx, copy, copy + 1, message) {
                report
                    .note("the macro uses its argument more than once; pass a value without side effects")
                    .emit();
            }
        }
    }
}
