mod toy;

use toy::{ATOM, COMMENT, FILE, L_PAREN, LIST, R_PAREN, parse};
use tx0_syntax::{
    Element, NodeId, Parser, SyntaxKind, SyntaxToken, SyntaxTree, TokenId, TokenSet, WalkEvent,
};
use tx0_testkit::{Rng, for_each_seed};

fn random_text(rng: &mut Rng) -> Vec<u8> {
    const PIECES: [&[u8]; 12] =
        [b"(", b")", b"a", b"bc", b" ", b"\n", b"\t", b";c\n", b";!d\n", b"#", b"\xff", b"(x y)"];
    (0..rng.below(60)).flat_map(|_| rng.pick(&PIECES).iter().copied()).collect()
}

fn check(tree: &SyntaxTree, text: &[u8]) {
    tree.validate().unwrap_or_else(|error| panic!("{error}\n{}", tree.dump()));
    assert_eq!(tree.print(), text);
}

#[test]
fn any_input_gives_a_valid_lossless_tree() {
    for_each_seed(2_000, |seed| {
        let text = random_text(&mut Rng::new(seed));
        let tree = parse(&text);
        check(&tree, &text);
        assert_eq!(tree, parse(&text), "parsing is deterministic");
    });
}

#[test]
fn empty_input_has_root_and_eof() {
    let tree = parse(b"");
    check(&tree, b"");
    assert_eq!(tree.dump(), "FILE 0..0\n  EOF 0..0 \"\"\n");
}

#[test]
fn dump_shows_nodes_tokens_comments_and_errors() {
    let tree = parse(b";!dir\n(a ;c\n (b)) #");
    let expected = "\
FILE 6..19
  LIST 6..17
    COMMENT 0..5 \";!dir\" directive
    L_PAREN 6..7 \"(\"
    ATOM 7..8 \"a\"
    LIST 13..16
      COMMENT 9..11 \";c\"
      L_PAREN 13..14 \"(\"
      ATOM 14..15 \"b\"
      R_PAREN 15..16 \")\"
    R_PAREN 16..17 \")\"
  ERROR 18..19
    UNKNOWN 18..19 \"#\"
  EOF 19..19 \"\"
error 18..19: unknown character
error 18..19: expected atom or list
";
    assert_eq!(tree.dump(), expected);
}

#[test]
fn unclosed_lists_report_missing_tokens() {
    let tree = parse(b"((a");
    check(&tree, b"((a");
    let messages: Vec<_> = tree.errors().iter().map(|e| e.message.as_str()).collect();
    assert_eq!(messages, ["expected `)`"], "one error per place");
}

#[test]
fn deep_nesting_stops_at_the_limit() {
    let text = "(".repeat(10_000).into_bytes();
    let tree = parse(&text);
    check(&tree, &text);
    let depth = tree.root().descendants().map(|node| node.ancestors().count()).max().unwrap();
    assert_eq!(depth, 65);
}

/// Navigation must agree with a direct reading of the arrays.
#[test]
fn navigation_agrees_with_the_arrays() {
    for_each_seed(500, |seed| {
        let text = random_text(&mut Rng::new(seed));
        let tree = parse(&text);
        for node in tree.root().descendants() {
            for child in node.children() {
                assert_eq!(child.parent(), Some(node));
            }
            let mut siblings = node.children();
            if let Some(first) = siblings.next() {
                let chain: Vec<_> = std::iter::successors(Some(first), |n| n.next_sibling()).collect();
                assert_eq!(chain, node.children().collect::<Vec<_>>());
            }
            let element_tokens: Vec<TokenId> = node
                .elements()
                .flat_map(|element| match element {
                    Element::Token(token) => vec![token.id()],
                    Element::Node(child) => child.tokens().map(SyntaxToken::id).collect(),
                })
                .collect();
            let all: Vec<TokenId> = node.tokens().map(SyntaxToken::id).collect();
            assert_eq!(element_tokens, all);
            for token in node.child_tokens() {
                assert_eq!(token.parent(), node);
            }
            for token in node.tokens() {
                assert_eq!(node.token_parent(token.id()), Some(token.parent()));
            }
        }
        for token in tree.root().tokens() {
            assert!(token.parent().token_ids().contains(&token.id().0));
        }
        let walked: Vec<TokenId> = tree
            .root()
            .preorder()
            .filter_map(|event| match event {
                WalkEvent::Token(token) => Some(token.id()),
                _ => None,
            })
            .collect();
        assert_eq!(walked, tree.root().tokens().map(SyntaxToken::id).collect::<Vec<_>>());
        let entered = tree.root().preorder().filter(|e| matches!(e, WalkEvent::Enter(_))).count();
        assert_eq!(entered, tree.nodes().len());
    });
}

#[test]
fn token_at_offset_finds_the_owner_of_every_byte() {
    for_each_seed(300, |seed| {
        let text = random_text(&mut Rng::new(seed));
        let tree = parse(&text);
        let mut owner = vec![0; text.len()];
        for token in tree.root().tokens() {
            for piece in token.leading_trivia() {
                owner[piece.text_range().to_range()].fill(token.id().0);
            }
            owner[token.text_range().to_range()].fill(token.id().0);
        }
        for (offset, &expected) in owner.iter().enumerate() {
            let offset = u32::try_from(offset).unwrap();
            assert_eq!(tree.token_at_offset(offset).id(), TokenId(expected), "offset {offset}");
        }
        let end = u32::try_from(text.len()).unwrap();
        assert_eq!(tree.token_at_offset(end).kind(), SyntaxKind::EOF);
    });
}

#[test]
fn node_text_excludes_leading_trivia() {
    let tree = parse(b"  ; c\n (a  b) ");
    let list = tree.root().child(LIST).unwrap();
    assert_eq!(list.text(), b"(a  b)");
    assert_eq!(tree.root().kind(), FILE);
    assert_eq!(list.first_token().unwrap().kind(), L_PAREN);
    assert_eq!(list.last_token().unwrap().kind(), R_PAREN);
    assert_eq!(list.child_token(ATOM).unwrap().text(), b"a");
    let trivia: Vec<_> =
        list.first_token().unwrap().leading_trivia().map(tx0_syntax::TriviaPiece::kind).collect();
    assert_eq!(trivia.iter().filter(|&&kind| kind == COMMENT).count(), 1);
    assert_eq!(tree.node(NodeId(1)), list);
}

#[test]
fn child_token_is_the_first_matching_token_among_the_elements() {
    for_each_seed(500, |seed| {
        let text = random_text(&mut Rng::new(seed));
        let tree = parse(&text);
        for node in tree.root().descendants() {
            for kind in [L_PAREN, R_PAREN, ATOM, SyntaxKind::EOF, SyntaxKind::ERROR] {
                let expected = node.child_tokens().find(|token| token.kind() == kind);
                assert_eq!(node.child_token(kind), expected, "seed {seed}");
            }
        }
    });
}

#[test]
fn token_sets() {
    let set = TokenSet::new(&[L_PAREN, ATOM]);
    assert!(set.contains(L_PAREN) && set.contains(ATOM) && !set.contains(R_PAREN));
    assert!(set.union(TokenSet::new(&[R_PAREN])).contains(R_PAREN));
    assert!(!TokenSet::EMPTY.contains(SyntaxKind::EOF));
    assert!(!set.contains(SyntaxKind::new(300)));
}

#[test]
fn kind_names_and_descriptions() {
    let toy = &toy::TOY;
    assert_eq!(toy.kind_name(LIST), "LIST");
    assert_eq!(toy.kind_name(SyntaxKind::ERROR), "ERROR");
    assert_eq!(toy.describe(R_PAREN), "`)`");
    assert_eq!(toy.describe(SyntaxKind::EOF), "end of file");
    assert_eq!(toy.kind_name(SyntaxKind::new(1000)), "?");
}

/// A lexer that leaves a gap or overlap must be caught by the validator.
#[test]
fn validator_catches_broken_lexers() {
    let text = b"ab";
    let mut gap = tx0_syntax::Lexed::new(text);
    gap.token(ATOM, 1);
    gap.finish(text.len());
    let tree = SyntaxTree::parse(&toy::TOY, text, gap, FILE, bump_one);
    assert!(tree.validate().is_err());

    let mut short = tx0_syntax::Lexed::new(text);
    short.token(ATOM, 0);
    short.finish(1);
    let tree = SyntaxTree::parse(&toy::TOY, text, short, FILE, bump_one);
    assert!(tree.validate().is_err());
}

fn bump_one(p: &mut Parser<'_>) {
    p.bump();
}

/// What `covering` must give: the first child that contains the range, level by level.
fn covering_by_children(
    root: tx0_syntax::SyntaxNode<'_>,
    start: u32,
    end: u32,
) -> Option<tx0_syntax::SyntaxNode<'_>> {
    let contains = |n: tx0_syntax::SyntaxNode<'_>| n.text_range().start <= start && end <= n.text_range().end;
    if !contains(root) {
        return None;
    }
    let mut node = root;
    while let Some(child) = node.children().find(|&c| contains(c)) {
        node = child;
    }
    Some(node)
}

#[test]
fn covering_is_the_first_child_that_contains_the_range_at_each_level() {
    for_each_seed(300, |seed| {
        let text = random_text(&mut Rng::new(seed));
        let tree = parse(&text);
        let len = u32::try_from(text.len()).unwrap();
        for node in std::iter::once(tree.root()).chain(tree.root().descendants()) {
            for start in 0..=len + 1 {
                for end in start..=len + 1 {
                    assert_eq!(
                        node.covering(start, end),
                        covering_by_children(node, start, end),
                        "{start}..{end} in {node:?} of {:?}",
                        String::from_utf8_lossy(&text)
                    );
                }
            }
        }
    });
}

#[test]
fn prev_sibling_is_the_child_before() {
    for_each_seed(300, |seed| {
        let text = random_text(&mut Rng::new(seed));
        let tree = parse(&text);
        for node in std::iter::once(tree.root()).chain(tree.root().descendants()) {
            let mut before = None;
            for child in node.children() {
                assert_eq!(child.prev_sibling(), before);
                before = Some(child);
            }
        }
        assert_eq!(tree.root().prev_sibling(), None);
    });
}
