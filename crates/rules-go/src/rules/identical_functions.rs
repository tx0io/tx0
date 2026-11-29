use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, FUNC_DECL, IDENT, PARAM_LIST, RECEIVER, RESULT, TYPE_NAME};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::same_tokens;

/// Two functions with the same body are copies: a fix made to one is easily missed in the
/// other, and readers must compare them to see that they are the same. One can call the
/// other, or both can share a helper.
///
/// Functions and methods of the file are compared by their parameter lists, results and
/// bodies, token by token. Bodies with fewer than three statements are left alone, since
/// short functions such as getters are often alike by nature; so are methods of different
/// receiver types, which may have to look alike to satisfy an interface.
pub(crate) struct IdenticalFunctions(RuleInfo);

impl IdenticalFunctions {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-functions",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "two functions of a file have the same parameters, results and body",
        ))
    }
}

impl Default for IdenticalFunctions {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IdenticalFunctions {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let functions: Vec<_> = cx
            .nodes_of(FUNC_DECL)
            .filter(|f| f.child(BLOCK).is_some_and(|b| b.children().count() >= 3))
            .collect();
        // Comparing every pair is quadratic; only bodies with the same significant tokens can
        // be alike, so group them by their number and a hash of the tokens and compare within
        // the group.
        let key = |f: SyntaxNode<'_>| {
            let mut hasher = DefaultHasher::new();
            let mut count = 0usize;
            let tokens = f.child(BLOCK).into_iter().flat_map(SyntaxNode::tokens);
            for token in tokens.filter(|t| !t.text().is_empty()) {
                token.kind().hash(&mut hasher);
                token.text().hash(&mut hasher);
                count += 1;
            }
            (count, hasher.finish())
        };
        let mut groups: HashMap<(usize, u64), Vec<SyntaxNode<'_>>> = HashMap::new();
        for function in &functions {
            let group = groups.entry(key(*function)).or_default();
            let original = group.iter().copied().find(|other| alike(*other, *function));
            group.push(*function);
            let Some(original) = original else {
                continue;
            };
            let (Some(name), Some(first)) = (function.child_token(IDENT), original.child_token(IDENT)) else {
                continue;
            };
            let (name, first) = (
                String::from_utf8_lossy(name.text()).into_owned(),
                String::from_utf8_lossy(first.text()).into_owned(),
            );
            let range = function
                .child_token(IDENT)
                .map_or_else(|| function.text_range(), tx0_syntax::SyntaxToken::text_range);
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(*function),
                format!("`{name}` has the same parameters and body as `{first}`"),
            )
            .label(original, "the first copy")
            .emit();
        }
    }
}

fn receiver_type(function: SyntaxNode<'_>) -> Option<&[u8]> {
    let receiver = function.child(RECEIVER)?;
    Some(receiver.descendants().find(|n| n.kind() == TYPE_NAME)?.child_token(IDENT)?.text())
}

fn alike(a: SyntaxNode<'_>, b: SyntaxNode<'_>) -> bool {
    let same = |kind| match (a.child(kind), b.child(kind)) {
        (Some(x), Some(y)) => same_tokens(x, y),
        (None, None) => true,
        _ => false,
    };
    receiver_type(a) == receiver_type(b) && same(PARAM_LIST) && same(RESULT) && same(BLOCK)
}
