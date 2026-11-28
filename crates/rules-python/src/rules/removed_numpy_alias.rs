use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::ATTRIBUTE_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::api::{guess, qualified};
use crate::scope::Scopes;

/// `np.int`, `np.float`, `np.object`: `NumPy`'s aliases of the builtin types were
/// deprecated in 1.20 and removed in 1.24, so the attribute raises `AttributeError` with
/// current `NumPy`. The builtins themselves, or sized types such as `np.int64`, are meant.
/// `np.bool` and `np.long`, which `NumPy` 2 brought back as names of its own types, are
/// left alone.
pub(crate) struct RemovedNumpyAlias(RuleInfo);

impl RemovedNumpyAlias {
    pub(crate) fn new() -> Self {
        Self(info(
            "removed-numpy-alias",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a NumPy alias of a builtin type that NumPy 1.24 removed is used",
        ))
    }
}

impl Default for RemovedNumpyAlias {
    fn default() -> Self {
        Self::new()
    }
}

const ALIASES: &[&str] = &["int", "float", "complex", "object", "str", "unicode"];

impl Rule for RemovedNumpyAlias {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ATTRIBUTE_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for attr in cx.nodes_of(ATTRIBUTE_EXPR) {
            let Some(last) = crate::api::last_name(attr) else { continue };
            let Some(alias) = ALIASES.iter().find(|a| a.as_bytes() == last) else { continue };
            if guess(cx, attr).is_none_or(|g| g != format!("numpy.{alias}")) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if qualified(scopes, attr).is_none_or(|q| q != format!("numpy.{alias}")) {
                continue;
            }
            let builtin = match *alias {
                "unicode" => "str",
                other => other,
            };
            cx.report(attr, format!("NumPy 1.24 removed `numpy.{alias}`; use the builtin `{builtin}`"))
                .emit();
        }
    }
}
