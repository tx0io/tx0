use tx0_c::kind::{ASSIGN_EXPR, BINARY_EXPR, MINUS, MINUS_EQ, NAME_REF, PLUS, PLUS_EQ, SIZEOF_EXPR, STAR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::parts::{text, wide_elements};
use super::{as_written, info};
use crate::scope::{Decl, Scopes};
use crate::syntax::{operation, unparen};

/// `int *p; ... p + i * sizeof(int)`: adding to a pointer already counts in elements, so a
/// byte offset made with `sizeof` is multiplied by the size of an element a second time and
/// the result points far past the place meant, often past the end of the buffer. `p + i`
/// was meant, or arithmetic on a `char *` if the offset really is in bytes.
///
/// The pointer must be a variable the file declares as a pointer or array whose elements
/// are certainly wider than a byte, and the offset `sizeof` itself or a product with a
/// `sizeof` factor.
pub(crate) struct PointerOffsetScaledTwice(RuleInfo);

impl PointerOffsetScaledTwice {
    pub(crate) fn new() -> Self {
        Self(info(
            "pointer-offset-scaled-twice",
            Tier::Recommended,
            Level::Warning,
            &["bug", "security", "cwe-468"],
            "a byte size made with `sizeof` is added to a pointer to wider elements, which scales it again",
        ))
    }
}

impl Default for PointerOffsetScaledTwice {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PointerOffsetScaledTwice {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SIZEOF_EXPR]).text(&["sizeof"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("sizeof") {
            return;
        }
        let scopes = Scopes::of(cx);
        let sizes: Vec<_> = cx.nodes_of(SIZEOF_EXPR).collect();
        let mut seen: Vec<tx0_syntax::NodeId> = Vec::new();
        for size in sizes {
            let Some(offset) = offset_around(size) else { continue };
            if seen.contains(&offset.id()) {
                continue;
            }
            seen.push(offset.id());
            let Some(sum) = offset.parent() else { continue };
            let Some(op) = operation(sum) else { continue };
            let pointer = match (sum.kind(), op.op()) {
                (k, o) if k == BINARY_EXPR && o == PLUS => {
                    if op.right == offset {
                        op.left
                    } else {
                        op.right
                    }
                }
                (k, o) if k == BINARY_EXPR && o == MINUS && op.right == offset => op.left,
                (k, o) if k == ASSIGN_EXPR && (o == PLUS_EQ || o == MINUS_EQ) && op.right == offset => {
                    op.left
                }
                _ => continue,
            };
            let pointer = unparen(pointer);
            if pointer.kind() != NAME_REF {
                continue;
            }
            let Some(decl) = scopes.decl_of(pointer).filter(Decl::is_object) else { continue };
            if !wide_elements(&decl, true) || !as_written(&scopes, sum) {
                continue;
            }
            let name = text(decl.name);
            cx.report(
                offset,
                format!("this offset in bytes is scaled again by the size of what `{name}` points to"),
            )
            .label(decl.node, "declared here")
            .note(format!(
                "add a count of elements to `{name}`, or convert it to `char *` for an offset in bytes"
            ))
            .emit();
        }
    }
}

/// The offset a `sizeof` makes: the `sizeof` itself, or the product it is a factor of,
/// through parentheses and further factors.
fn offset_around(size: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut node = size;
    loop {
        let parent = node.parent()?;
        let kind = parent.kind();
        if kind == tx0_c::kind::PAREN_EXPR
            || (kind == BINARY_EXPR && operation(parent).is_some_and(|o| o.op() == STAR))
        {
            node = parent;
        } else {
            return Some(node);
        }
    }
}
