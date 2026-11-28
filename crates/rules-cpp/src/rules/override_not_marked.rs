use tx0_cpp::kind::{
    BASE_CLAUSE, BASE_SPEC, CLASS_SPEC, DESTRUCTOR_NAME, NAME, TYPEDEF_NAME, VIRT_SPECIFIER,
};

use crate::cxx::{class_members, class_name, params, segments};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Without `override`, a function meant to override that differs in a parameter or in `const`
/// silently declares a new function, and a later change to the base breaks the override
/// without a compiler error. `override` makes the compiler check it. The base class must be
/// defined in the file.
pub(crate) struct OverrideNotMarked(RuleInfo);

impl OverrideNotMarked {
    pub(crate) fn new() -> Self {
        Self(info(
            "override-not-marked",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a member function overrides a virtual function of a base class in the file without saying `override`",
        ))
    }
}

impl Default for OverrideNotMarked {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OverrideNotMarked {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("virtual") {
            return;
        }
        let classes: Vec<_> =
            cx.nodes_of(CLASS_SPEC).filter(|c| c.child(tx0_cpp::kind::MEMBER_LIST).is_some()).collect();
        let virtuals_of = |name: &[u8]| -> Vec<(Vec<u8>, usize, bool)> {
            classes
                .iter()
                .filter(|c| class_name(**c) == Some(name))
                .flat_map(|c| class_members(*c))
                .filter(super::super::cxx::Member::is_virtual)
                .filter_map(|m| {
                    let n = m.name().filter(|n| n.kind() == NAME)?;
                    let function = m.function?;
                    Some((
                        n.text().to_vec(),
                        params(function).len(),
                        function.child_token(tx0_cpp::kind::CONST_KW).is_some(),
                    ))
                })
                .collect()
        };
        let mut found = Vec::new();
        for class in &classes {
            let Some(clause) = class.child(BASE_CLAUSE) else { continue };
            let mut inherited = Vec::new();
            for base in clause.children().filter(|c| c.kind() == BASE_SPEC) {
                if let Some(base_name) =
                    base.child(TYPEDEF_NAME).and_then(segments).and_then(|s| s.last().copied())
                {
                    inherited.extend(virtuals_of(base_name));
                }
            }
            if inherited.is_empty() {
                continue;
            }
            for member in class_members(*class) {
                let Some(function) = member.function else { continue };
                let Some(name) = member.name().filter(|n| n.kind() == NAME && n.kind() != DESTRUCTOR_NAME)
                else {
                    continue;
                };
                if function.child(VIRT_SPECIFIER).is_some() || member.defaulted().is_some() {
                    continue;
                }
                let count = params(function).len();
                let constant = function.child_token(tx0_cpp::kind::CONST_KW).is_some();
                if inherited
                    .iter()
                    .any(|(n, c, k)| n.as_slice() == name.text() && *c == count && *k == constant)
                {
                    found.push(name);
                }
            }
        }
        for name in found {
            let written = String::from_utf8_lossy(name.text());
            cx.report(name, format!("`{written}` overrides a virtual function without `override`"))
                .note("add `override` so that the compiler checks the signature")
                .emit();
        }
    }
}
