use tx0_cpp::kind::{
    BASE_CLAUSE, BASE_SPEC, CLASS_SPEC, CTOR_INITIALIZER, MEM_INITIALIZER, NAME, TYPEDEF_NAME,
};

use crate::cxx::{class_members, class_name, params, segments, takes_own_class};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// In `Derived(const Derived &other) : member(other.member) {}` the base class is missing from
/// the initializer list, so it is built with its default constructor and the copy loses the
/// base's state. Listing `Base(other)` copies it.
pub(crate) struct CopyConstructorSkipsBase(RuleInfo);

impl CopyConstructorSkipsBase {
    pub(crate) fn new() -> Self {
        Self(info(
            "copy-constructor-skips-base",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a copy constructor of a derived class does not copy its base class, which is default-constructed instead",
        ))
    }
}

impl Default for CopyConstructorSkipsBase {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CopyConstructorSkipsBase {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_SPEC) {
            let Some(name) = class_name(class) else { continue };
            let Some(clause) = class.child(BASE_CLAUSE) else { continue };
            let bases: Vec<&[u8]> = clause
                .children()
                .filter(|c| c.kind() == BASE_SPEC)
                .filter_map(|b| b.child(TYPEDEF_NAME).and_then(segments).and_then(|s| s.last().copied()))
                .collect();
            if bases.is_empty() {
                continue;
            }
            for member in class_members(class) {
                let Some(function) = member.function else { continue };
                if member.name().is_none_or(|n| n.kind() != NAME || n.text() != name) {
                    continue;
                }
                let all = params(function);
                let [only] = all.as_slice() else { continue };
                if !takes_own_class(*only, name) || only.text().windows(2).any(|w| w == b"&&") {
                    continue;
                }
                let Some(list) = member.node.child(CTOR_INITIALIZER) else { continue };
                let initialized: Vec<&[u8]> = list
                    .children()
                    .filter(|c| c.kind() == MEM_INITIALIZER)
                    .filter_map(|i| i.first_child().and_then(segments).and_then(|s| s.last().copied()))
                    .collect();
                // An initializer that names neither a member nor a base may be an alias of a
                // base, or a constructor of the class it delegates to.
                let fields: Vec<&[u8]> = class_members(class)
                    .iter()
                    .filter(|m| m.is_data())
                    .flat_map(|m| m.node.children().filter(|c| c.kind() == tx0_cpp::kind::INIT_DECLARATOR))
                    .filter_map(|i| {
                        i.first_child()
                            .and_then(crate::syntax::declarator_name)
                            .map(tx0_syntax::SyntaxToken::text)
                    })
                    .collect();
                if initialized.iter().any(|i| !fields.contains(i) && !bases.contains(i))
                    || member.node.parent().is_some_and(|p| p.kind() == tx0_cpp::kind::TEMPLATE_DECL)
                {
                    continue;
                }
                // Only bases of the file that hold data lose something when default-constructed.
                let stateful = |base: &&&[u8]| {
                    cx.nodes_of(CLASS_SPEC).any(|c| {
                        class_name(c) == Some(**base)
                            && class_members(c).iter().any(crate::cxx::Member::is_data)
                    })
                };
                let missing: Vec<_> =
                    bases.iter().filter(|b| !initialized.contains(b)).filter(stateful).collect();
                let Some(first) = missing.first() else { continue };
                let base = String::from_utf8_lossy(first);
                cx.report(list, format!("the copy constructor does not copy the base class `{base}`"))
                    .note(format!("add `{base}(other)` to the initializer list"))
                    .emit();
            }
        }
    }
}
