use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{COMPOUND_STMT, DECLARATION, EXPR_STMT, INDEX_EXPR, INIT_DECLARATOR, NAME_REF};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::cxx::{MemberCall, std_template};
use crate::scope::{Decl, Scopes};
use crate::syntax::unparen;

/// `std::vector<int> v; v.reserve(n); v[0] = 1;`: `reserve` only sets aside memory, the
/// vector still has no elements, and `v[0]` reaches past its end, which is undefined.
/// `resize` makes the elements, or `push_back` adds them one by one.
///
/// The rule looks at a vector declared empty in a block, whose next use is `reserve` and
/// whose use after that indexes it with `[]`.
pub(crate) struct IndexAfterReserve(RuleInfo);

impl IndexAfterReserve {
    pub(crate) fn new() -> Self {
        Self(info(
            "index-after-reserve",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-787"],
            "an empty vector is indexed after `reserve`, which allocates memory but adds no elements",
        ))
    }
}

impl Default for IndexAfterReserve {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IndexAfterReserve {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("reserve") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for block in cx.nodes_of(COMPOUND_STMT) {
            let statements: Vec<_> = block.children().collect();
            for (i, statement) in statements.iter().enumerate() {
                if statement.kind() != DECLARATION {
                    continue;
                }
                let Some(specifiers) = statement.child(tx0_cpp::kind::SPECIFIERS) else { continue };
                if std_template(cx, specifiers, &["vector"]).is_none() {
                    continue;
                }
                for init in statement.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                    // Declared empty: a plain name, no initializer.
                    if init.children().count() != 1
                        || init.first_child().is_none_or(|d| d.kind() != tx0_cpp::kind::NAME)
                    {
                        continue;
                    }
                    let is_vector = |n: SyntaxNode<'_>| {
                        n.kind() == NAME_REF && scopes.decl_of(n).is_some_and(|d: Decl<'_>| d.node == init)
                    };
                    let mut uses = statements[i + 1..]
                        .iter()
                        .filter_map(|s| s.descendants().find(|n| is_vector(*n)).map(|n| (*s, n)));
                    let Some((reserve, first)) = uses.next() else { continue };
                    let reserves = reserve.kind() == EXPR_STMT
                        && reserve
                            .first_child()
                            .map(unparen)
                            .and_then(MemberCall::of)
                            .is_some_and(|c| c.name == b"reserve" && unparen(c.object) == first);
                    if !reserves {
                        continue;
                    }
                    let Some((_, next)) = uses.next() else { continue };
                    let Some(index) =
                        next.parent().filter(|p| p.kind() == INDEX_EXPR && p.first_child() == Some(next))
                    else {
                        continue;
                    };
                    if as_written(&scopes, index) && as_written(&scopes, reserve) {
                        found.push((index, String::from_utf8_lossy(first.text()).into_owned()));
                    }
                }
            }
        }
        for (index, name) in found {
            cx.report(index, format!("`{name}` has no elements yet: `reserve` adds none"))
                .note("use `resize` to make the elements, or add them with `push_back`")
                .emit();
        }
    }
}
