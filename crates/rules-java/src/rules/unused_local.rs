use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{DECLARATOR, FOREACH_STMT, LOCAL_VAR_DECL, NAME};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::{Occurrences, enclosing_code};

/// A local variable that is declared and never mentioned again is left over from an edit,
/// or stands for work that was meant to use it.
///
/// A variable counts as used when its name occurs anywhere else in the method, lambda or
/// initializer it is declared in. The variables of enhanced `for` loops, which have to be
/// declared, are left alone, and so are `_` and names that start with `ignored` or
/// `unused`, which say that the value is dropped on purpose. The initializer still runs,
/// so there is no fix that removes it.
pub(crate) struct UnusedLocal(RuleInfo);

impl UnusedLocal {
    pub(crate) fn new() -> Self {
        Self(info(
            "dead-local-variable",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a local variable is never read or written after its declaration",
        ))
    }
}

impl Default for UnusedLocal {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedLocal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DECLARATOR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut occurrences = None;
        let text = cx.tree().text();
        let mut found = Vec::new();
        for decl in cx.nodes_of(DECLARATOR) {
            let Some(local) = decl.parent().filter(|p| p.kind() == LOCAL_VAR_DECL) else { continue };
            if local.parent().is_some_and(|p| p.kind() == FOREACH_STMT) {
                continue;
            }
            let Some(name) = decl.child(NAME) else { continue };
            let word = name.text();
            if word == b"_" || word.starts_with(b"ignored") || word.starts_with(b"unused") {
                continue;
            }
            let Some(code) = enclosing_code(decl) else { continue };
            let range = code.text_range();
            let occurrences = occurrences.get_or_insert_with(|| Occurrences::of(cx));
            if occurrences.count_in(text, word, range.start, range.end) == 1 {
                found.push((name, String::from_utf8_lossy(word).into_owned()));
            }
        }
        for (name, word) in found {
            cx.report(name, format!("the local variable `{word}` is never used")).emit();
        }
    }
}
