use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ASSIGN_STMT, EXPR_LIST, INDEX_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::copy_into_empty_slice::empty_slice;
use super::info;
use crate::scope::Scopes;
use crate::syntax::unparen;

/// ```go
/// names := make([]string, 0, len(users))
/// for i, u := range users {
///     names[i] = u.Name
/// }
/// ```
/// A slice made with length zero has no elements, whatever its capacity, so assigning to
/// `names[i]` panics with an index out of range on the first iteration. The length was
/// meant to be `len(users)`, or the values were meant to be appended.
///
/// Reported is an assignment to an element of a local variable declared in the function
/// as a slice of length zero, by `make` with the length `0`, an empty slice literal or
/// `var s []T`, when the function never assigns the variable again, takes its address,
/// ranges over it or asks for its length or capacity.
pub(crate) struct IndexIntoEmptySlice(RuleInfo);

impl IndexIntoEmptySlice {
    pub(crate) fn new() -> Self {
        Self(info(
            "index-into-empty-slice",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "an element of a slice of length zero is assigned, which panics",
        ))
    }
}

impl Default for IndexIntoEmptySlice {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IndexIntoEmptySlice {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for assign in cx.nodes_of(ASSIGN_STMT) {
            let Some(targets) = assign.first_child().filter(|t| t.kind() == EXPR_LIST) else { continue };
            for target in targets.children().filter(|t| t.kind() == INDEX_EXPR) {
                let Some(slice) = target.first_child().map(unparen) else { continue };
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                let Some(declared) = empty_slice(scopes, slice) else { continue };
                let name = String::from_utf8_lossy(slice.text()).into_owned();
                cx.report(target, format!("`{name}` has length zero, so assigning an element of it panics"))
                    .label(declared, "declared empty here")
                    .note("make the slice with the length it needs, or use `append`")
                    .emit();
            }
        }
    }
}
