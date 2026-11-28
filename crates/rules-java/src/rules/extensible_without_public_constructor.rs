use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{ABSTRACT_KW, CLASS_DECL, CONSTRUCTOR_DECL, FINAL_KW, NAME, PRIVATE_KW, SOURCE_FILE};

use crate::decl;

/// A class whose constructors are all private can be extended only by classes nested in
/// it. When none is, `final` states what is already true and lets readers and tools rely
/// on it.
///
/// Reported is a top-level class that is neither final nor abstract, with at least one
/// constructor, all of them private, and no class declared in the file that extends it.
pub(crate) struct ExtensibleWithoutPublicConstructor(RuleInfo);

impl ExtensibleWithoutPublicConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "private-constructors-non-final",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a class has only private constructors but is not final, though nothing outside it can extend it",
        ))
    }
}

impl Default for ExtensibleWithoutPublicConstructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExtensibleWithoutPublicConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if class.parent().is_none_or(|p| p.kind() != SOURCE_FILE) {
                continue;
            }
            if decl::has_modifier(class, FINAL_KW)
                || decl::has_modifier(class, ABSTRACT_KW)
                || decl::has_modifier(class, tx0_java::kind::SEALED_KW)
            {
                continue;
            }
            let ctors: Vec<_> = decl::members(class).filter(|m| m.kind() == CONSTRUCTOR_DECL).collect();
            if ctors.is_empty() || !ctors.iter().all(|c| decl::has_modifier(*c, PRIVATE_KW)) {
                continue;
            }
            let Some(name) = decl::name(class) else { continue };
            let extended =
                cx.nodes_of(CLASS_DECL).any(|c| decl::has_supertype(c, &String::from_utf8_lossy(name)))
                    || cx.nodes_of(tx0_java::kind::NEW_EXPR).any(|n| {
                        n.child(tx0_java::kind::CLASS_BODY).is_some()
                            && n.child(tx0_java::kind::CLASS_TYPE).and_then(decl::simple_name) == Some(name)
                    });
            if !extended {
                found.push(class);
            }
        }
        for class in found {
            cx.report(
                class.child(NAME).unwrap_or(class),
                "only private constructors, yet the class is not final",
            )
            .emit();
        }
    }
}
