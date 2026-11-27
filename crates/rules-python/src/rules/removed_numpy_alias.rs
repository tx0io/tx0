use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ATTRIBUTE_EXPR, IDENT};
use tx0_rule::{Context, Rule};

use crate::calls::dotted;
use crate::scope::Scopes;

use super::info;

/// `np.int`, `np.float`, `np.object`, `np.str` and `np.complex` were only other names for
/// the builtins; `NumPy` deprecated them in 1.20 and removed them in 1.24, and `np.unicode`
/// in 2.0. (`np.bool` and `np.long` came back in 2.0 as `NumPy` types.) Code that uses them raises `AttributeError`. The
/// builtin itself, or a sized type such as `np.int64`, takes their place. Reported are
/// attributes of the module `numpy` as the file's imports name it.
pub(crate) struct RemovedNumpyAlias(RuleInfo);

impl RemovedNumpyAlias {
    pub(crate) fn new() -> Self {
        Self(info(
            "removed-numpy-alias",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a NumPy alias of a builtin type, such as `np.int`, is used, which NumPy removed",
        ))
    }
}

impl Default for RemovedNumpyAlias {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RemovedNumpyAlias {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for attr in cx.nodes_of(ATTRIBUTE_EXPR) {
            let Some(name) = attr.child_token(IDENT) else { continue };
            let builtin = match name.text() {
                b"int" => "int",
                b"float" => "float",
                b"object" => "object",
                b"str" | b"unicode" => "str",
                b"complex" => "complex",
                _ => continue,
            };
            let Some(module) = attr.first_child() else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if dotted(scopes, module).as_deref() != Some("numpy") {
                continue;
            }
            let text = cx.text_of(attr).to_owned();
            cx.report(
                attr,
                format!("`{text}` was removed from NumPy; use `{builtin}` or a sized NumPy type"),
            )
            .emit();
        }
    }
}
