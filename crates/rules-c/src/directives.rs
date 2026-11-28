//! The preprocessor directives of a file in text order, with the groups of conditional
//! directives they form, for the rules about the preprocessor.

use tx0_c::kind::{DEFINE_DIRECTIVE, IDENT, MACRO_BODY, MACRO_PARAMS, NAME};
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode, SyntaxToken, SyntaxTree};

use crate::syntax::{CONDITIONALS, is_directive};

/// Every directive of a file, in text order, and for each the branches of conditional
/// groups it stands in.
#[derive(Debug, Default)]
pub(crate) struct Directives {
    /// The directives, in text order.
    pub(crate) all: Vec<NodeId>,
    /// For each directive, the branches it stands in, outermost first, as pairs of the
    /// index of the group's opening directive in `all` and the number of the branch.
    paths: Vec<Vec<(usize, usize)>>,
    /// For each conditional directive that opens a group, the index of its `#endif`.
    ends: Vec<(usize, usize)>,
}

impl Directives {
    fn new(tree: &SyntaxTree) -> Self {
        let all: Vec<NodeId> = tree
            .root()
            .descendants()
            .filter(|n| is_directive(n.kind()))
            .map(tx0_syntax::SyntaxNode::id)
            .collect();
        let mut paths = Vec::with_capacity(all.len());
        let mut ends = Vec::new();
        let mut open: Vec<(usize, usize)> = Vec::new();
        for (index, id) in all.iter().enumerate() {
            let node = tree.node(*id);
            if !CONDITIONALS.contains(&node.kind()) {
                paths.push(open.clone());
                continue;
            }
            match word(node) {
                b"if" | b"ifdef" | b"ifndef" => {
                    paths.push(open.clone());
                    open.push((index, 0));
                }
                b"endif" => {
                    if let Some((start, _)) = open.pop() {
                        ends.push((start, index));
                    }
                    paths.push(open.clone());
                }
                _ => {
                    if let Some(last) = open.last_mut() {
                        last.1 += 1;
                    }
                    let mut path = open.clone();
                    path.pop();
                    paths.push(path);
                }
            }
        }
        ends.sort_unstable();
        Self { all, paths, ends }
    }

    /// The directives of the file in text order.
    pub(crate) fn of(cx: &Context<'_>) -> std::rc::Rc<Self> {
        cx.shared(Self::new)
    }

    /// Whether two directives may both be read in one configuration: the branches of one
    /// are the same as, or enclose, those of the other.
    pub(crate) fn together(&self, a: usize, b: usize) -> bool {
        let (pa, pb) = (&self.paths[a], &self.paths[b]);
        let n = pa.len().min(pb.len());
        pa[..n] == pb[..n]
    }

    /// The directives that open the groups a directive stands in, outermost first, by index.
    pub(crate) fn enclosing(&self, index: usize) -> impl Iterator<Item = usize> + '_ {
        self.paths[index].iter().map(|(open, _)| *open)
    }

    /// The number of conditional groups a directive stands in.
    pub(crate) fn depth(&self, index: usize) -> usize {
        self.paths[index].len()
    }

    /// The index of the `#endif` that closes the group a directive opens.
    pub(crate) fn end_of(&self, index: usize) -> Option<usize> {
        let i = self.ends.binary_search_by_key(&index, |e| e.0).ok()?;
        Some(self.ends[i].1)
    }
}

/// The word after the `#` of a directive: `define`, `ifdef`, `endif`.
pub(crate) fn word(directive: SyntaxNode<'_>) -> &[u8] {
    directive.tokens().nth(1).map_or(&b""[..], |t| t.text())
}

/// The parts of a `#define`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Define<'a> {
    pub(crate) node: SyntaxNode<'a>,
    pub(crate) name: SyntaxToken<'a>,
    pub(crate) params: Option<SyntaxNode<'a>>,
    pub(crate) body: Option<SyntaxNode<'a>>,
}

impl<'a> Define<'a> {
    pub(crate) fn of(node: SyntaxNode<'a>) -> Option<Self> {
        if node.kind() != DEFINE_DIRECTIVE {
            return None;
        }
        let name = node.child(NAME)?.first_token()?;
        Some(Self { node, name, params: node.child(MACRO_PARAMS), body: node.child(MACRO_BODY) })
    }

    /// The names of the parameters, `...` left out.
    pub(crate) fn param_names(&self) -> Vec<SyntaxToken<'a>> {
        self.params.map(|p| p.child_tokens().filter(|t| t.kind() == IDENT).collect()).unwrap_or_default()
    }

    /// The tokens of the body, none for an empty one.
    pub(crate) fn body_tokens(&self) -> Vec<SyntaxToken<'a>> {
        self.body.map(|b| b.tokens().filter(|t| !t.text().is_empty()).collect()).unwrap_or_default()
    }
}
