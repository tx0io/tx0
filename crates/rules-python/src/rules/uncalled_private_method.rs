use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, CLASS_DEF, FUNCTION_DEF, IDENT, STRING};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::defs::decorators;
use crate::metrics::name_span;

/// `def __recompute(self):` that nothing calls: a name with two leading underscores and
/// no trailing ones is private to its class, since Python renames it to `_Class__name`
/// inside the class body. If the class itself never mentions it, no code can reach it
/// without spelling out the mangled name, and the method is dead.
///
/// Mentions are counted anywhere in the file, as the plain or the mangled name, so that
/// uses through `getattr` with a string, or from other classes of the file, also count.
/// Decorated methods and stubs are left alone.
pub(crate) struct UncalledPrivateMethod(RuleInfo);

impl UncalledPrivateMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "uncalled-private-method",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "nothing calls a method whose name is mangled private",
        ))
    }
}

impl Default for UncalledPrivateMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UncalledPrivateMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.path().rsplit_once('.').is_some_and(|(_, extension)| extension == "pyi") {
            return;
        }
        let mut words: Option<Vec<&[u8]>> = None;
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(name) = def.child_token(IDENT).map(tx0_syntax::SyntaxToken::text) else { continue };
            if !name.starts_with(b"__") || name.ends_with(b"__") || name.len() < 3 {
                continue;
            }
            let class = def.parent().filter(|b| b.kind() == BLOCK).and_then(tx0_syntax::SyntaxNode::parent);
            if class.is_none_or(|c| c.kind() != CLASS_DEF) || decorators(def).next().is_some() {
                continue;
            }
            let words = words.get_or_insert_with(|| {
                cx.tree()
                    .root()
                    .tokens()
                    .filter(|t| t.kind() == IDENT || t.kind() == STRING)
                    .map(tx0_syntax::SyntaxToken::text)
                    .collect()
            });
            // The definition itself is one mention; a mangled name or a string holding the
            // name is another.
            let mentions = words
                .iter()
                .filter(|w| {
                    **w == name
                        || (w.ends_with(name) && w.starts_with(b"_"))
                        || (w.len() > name.len() + 1
                            && w.windows(name.len()).any(|x| x == name)
                            && !w.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_'))
                })
                .count();
            if mentions > 1 {
                continue;
            }
            let shown = String::from_utf8_lossy(name).into_owned();
            cx.report_span(
                name_span(def),
                crate::symbol(def),
                format!("the private method `{shown}` is never called"),
            )
            .note("remove it, or call it where it was meant to be used")
            .emit();
        }
    }
}
