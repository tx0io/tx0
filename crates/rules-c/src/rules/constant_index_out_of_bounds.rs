use tx0_c::kind::{AMP, INDEX_EXPR, PREFIX_EXPR, SIZEOF_EXPR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::facts::{array_length, constant, name_of};
use crate::scope::{DeclKind, Scopes};
use crate::syntax::unparen;

/// `int a[4]; a[4] = 0;`: the index is a constant at or past the length of the array, or
/// negative, so the access is outside the array. Taking the address one past the end, as
/// `&a[4]`, is allowed and left alone, as is anything under `sizeof`.
///
/// The array must be a variable, not a parameter, declared in the file with a literal
/// length; the index must be written with literals.
pub(crate) struct ConstantIndexOutOfBounds(RuleInfo);

impl ConstantIndexOutOfBounds {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-index-out-of-bounds",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-787"],
            "an array is indexed with a constant outside its bounds",
        ))
    }
}

impl Default for ConstantIndexOutOfBounds {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantIndexOutOfBounds {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[INDEX_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for index in cx.nodes_of(INDEX_EXPR) {
            let mut parts = index.children();
            let (Some(base), Some(position)) = (parts.next(), parts.next()) else { continue };
            let Some(decl) = scopes.decl_of(base) else { continue };
            if decl.kind == DeclKind::Parameter || !decl.is_object() {
                continue;
            }
            let Some(length) = array_length(&decl).filter(|l| *l > 0) else { continue };
            let Some(value) = constant(position) else { continue };
            let length = i128::from(length);
            if (0..length).contains(&value) {
                continue;
            }
            let mut top = index;
            while let Some(parent) = top.parent().filter(|p| p.kind() == tx0_c::kind::PAREN_EXPR) {
                top = parent;
            }
            let address =
                top.parent().is_some_and(|p| p.kind() == PREFIX_EXPR && p.child_token(AMP).is_some());
            if (address && value == length) || index.ancestors().any(|a| a.kind() == SIZEOF_EXPR) {
                continue;
            }
            if !as_written(&scopes, index) || unparen(base).kind() != tx0_c::kind::NAME_REF {
                continue;
            }
            let name = name_of(decl.name);
            cx.report(index, format!("index {value} is outside `{name}`, which has {length} elements"))
                .label(decl.node, "declared here")
                .emit();
        }
    }
}
