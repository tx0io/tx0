use tx0_cpp::kind::CALL_EXPR;

use crate::cxx::{MemberCall, arguments, std_type, text};
use crate::scope::Scopes;
use crate::syntax::{same_tokens, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::find(a.begin(), b.end(), x)` walks from the start of `a` towards an end that `a`
/// never reaches; the range is invalid and the behaviour undefined. Both iterators of a range
/// come from the same container.
pub(crate) struct IteratorsOfDifferentContainers(RuleInfo);

impl IteratorsOfDifferentContainers {
    pub(crate) fn new() -> Self {
        Self(info(
            "iterators-of-different-containers",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an algorithm gets the begin of one container and the end of another as its range",
        ))
    }
}

impl Default for IteratorsOfDifferentContainers {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IteratorsOfDifferentContainers {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const CONTAINERS: [&str; 12] = [
            "vector",
            "list",
            "deque",
            "map",
            "set",
            "multimap",
            "multiset",
            "unordered_map",
            "unordered_set",
            "string",
            "array",
            "forward_list",
        ];
        if !cx.text().contains("end()") {
            return;
        }
        let scopes = Scopes::of(cx);
        let pairs: [(&[u8], &[u8]); 3] = [(b"begin", b"end"), (b"cbegin", b"cend"), (b"rbegin", b"rend")];
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(list) = call.child(tx0_cpp::kind::ARG_LIST) else { continue };
            let Some(args) = arguments(list) else { continue };
            if args.len() < 2 {
                continue;
            }
            let (Some(first), Some(second)) =
                (MemberCall::of(unparen(args[0])), MemberCall::of(unparen(args[1])))
            else {
                continue;
            };
            if !pairs.contains(&(first.name, second.name))
                || same_tokens(unparen(first.object), unparen(second.object))
            {
                continue;
            }
            // Both must be containers the file declares: iterators of views or ranges into
            // one buffer may form a range together.
            let container = |n: tx0_syntax::SyntaxNode<'_>| {
                scopes.decl_of(n).is_some_and(|d| std_type(cx, d.specifiers, &CONTAINERS).is_some())
            };
            if !container(first.object) || !container(second.object) {
                continue;
            }
            let (a, b) = (text(cx, first.object), text(cx, second.object));
            cx.report(call, format!("the range starts in `{a}` and ends in `{b}`"))
                .note("pass the begin and end of the same container")
                .emit();
        }
    }
}
