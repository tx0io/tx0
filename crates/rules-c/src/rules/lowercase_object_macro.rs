use tx0_c::kind::DEFINE_DIRECTIVE;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::directives::Define;

/// `#define buffer_size 512`: by convention macros are named in capitals, so that a
/// reader knows the name is replaced before compilation and has no address, type or
/// scope. A lowercase macro reads like a variable.
///
/// Only names without capitals count; names that start with an underscore and the
/// lowercase names the standard gives macros are left alone.
pub(crate) struct LowercaseObjectMacro(RuleInfo);

impl LowercaseObjectMacro {
    pub(crate) fn new() -> Self {
        Self(info(
            "lowercase-object-macro",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a macro without parameters has a name with lowercase letters, which reads like a variable",
        ))
    }
}

impl Default for LowercaseObjectMacro {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LowercaseObjectMacro {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(DEFINE_DIRECTIVE)
            .filter_map(Define::of)
            .filter(|d| d.params.is_none() && !d.body_tokens().is_empty())
            .filter(|d| {
                let name = d.name.text();
                !name.starts_with(b"_")
                    && name.iter().any(u8::is_ascii_lowercase)
                    && !name.iter().any(u8::is_ascii_uppercase)
            })
            .collect();
        for define in found {
            let name = String::from_utf8_lossy(define.name.text()).into_owned();
            if LEFT_ALONE.contains(&name.as_str()) {
                continue;
            }
            cx.report(define.node, format!("the macro `{name}` is named like a variable")).emit();
        }
    }
}

/// Names whose lowercase spelling is fixed by the standard or by convention.
const LEFT_ALONE: &[&str] = &[
    "bool",
    "true",
    "false",
    "inline",
    "restrict",
    "static_assert",
    "alignas",
    "alignof",
    "noreturn",
    "thread_local",
    "asm",
    "complex",
    "imaginary",
    "errno",
    "stdin",
    "stdout",
    "stderr",
    "offsetof",
];
