//! Shrinking must reach the known minimal failing case of simple properties, whatever case
//! failed first. Each property is run on its default cases and on a range of fixed seeds.

use tx0_testkit::{Config, Failure, Gen, find_failure};

/// The minimal failing case of `property`, from the cases of `name` and from many seeds.
/// Asserts that all of them shrink to the same value and returns it.
fn shrinks_to(name: &str, property: impl Fn(&mut Gen)) -> Vec<String> {
    let first = find(name, &Config::new(1_000), &property);
    for seed in 0..20 {
        let config = Config { seed: Some(seed), ..Config::new(1) };
        if let Some(failure) = find_failure(name, &config, &property) {
            assert_eq!(failure.values, first.values, "seed {seed} shrank differently");
        }
    }
    first.values
}

fn find(name: &str, config: &Config, property: impl Fn(&mut Gen)) -> Failure {
    find_failure(name, config, property).expect("the property fails")
}

#[test]
fn integer_shrinks_to_the_boundary() {
    let values = shrinks_to("boundary", |g| {
        let n = g.draw(tx0_testkit::Gen::int::<u64>);
        assert!(n < 1000);
    });
    assert_eq!(values, ["1000"]);
}

#[test]
fn negative_integer_shrinks_to_the_boundary() {
    let values = shrinks_to("negative", |g| {
        let n = g.draw(|g| g.int_in(-5_000..=5_000i32));
        assert!(n >= -10);
    });
    assert_eq!(values, ["-11"]);
}

#[test]
fn integer_in_offset_range_shrinks_towards_the_low_bound() {
    let values = shrinks_to("offset", |g| {
        let n = g.draw(|g| g.int_in(100..=200u8));
        assert!(n % 7 != 0);
    });
    assert_eq!(values, ["105"]);
}

#[test]
fn pair_shrinks_each_part() {
    let values = shrinks_to("pair", |g| {
        let (a, b) = g.draw(|g| (g.int::<u32>(), g.int::<u32>()));
        assert!(a < 10 || b < 20);
    });
    assert_eq!(values, ["(\n    10,\n    20,\n)"]);
}

#[test]
fn vector_shrinks_to_the_one_offending_element() {
    let values = shrinks_to("element", |g| {
        let items = g.draw(|g| g.vec(0..=50, tx0_testkit::Gen::int::<u16>));
        assert!(items.iter().all(|&x| x < 300));
    });
    assert_eq!(values, [format!("{:#?}", vec![300u16])]);
}

#[test]
fn vector_shrinks_to_the_shortest_length() {
    let values = shrinks_to("length", |g| {
        let items = g.draw(|g| g.vec(0..=50, tx0_testkit::Gen::int::<u16>));
        assert!(items.len() < 3);
    });
    assert_eq!(values, [format!("{:#?}", vec![0u16; 3])]);
}

#[test]
fn unsorted_vector_shrinks_to_two_elements() {
    let values = shrinks_to("sorted", |g| {
        let items = g.draw(|g| g.vec(0..=20, |g| g.int_in(0..=1000u32)));
        assert!(items.is_sorted());
    });
    assert_eq!(values, [format!("{:#?}", vec![1u32, 0])]);
}

#[test]
fn duplicate_shrinks_to_two_zeros() {
    let values = shrinks_to("unique", |g| {
        let mut items = g.draw(|g| g.vec(0..=30, |g| g.int_in(0..=50u8)));
        items.sort_unstable();
        assert!(items.windows(2).all(|w| w[0] != w[1]));
    });
    assert_eq!(values, [format!("{:#?}", vec![0u8, 0])]);
}

#[test]
fn string_shrinks_to_the_simplest_offending_character() {
    let values = shrinks_to("string", |g| {
        let text = g.draw(|g| g.string(0..=40));
        assert!(text.chars().all(|c| c.is_ascii_lowercase()));
    });
    assert_eq!(values, ["\"\\0\""]);
}

#[test]
fn string_from_an_alphabet_shrinks_to_its_first_letters() {
    let values = shrinks_to("alphabet", |g| {
        let text = g.draw(|g| g.string_of(0..=40, "xyz"));
        assert!(!text.contains("zz"));
    });
    assert_eq!(values, ["\"zz\""]);
}

#[derive(Debug)]
enum Tree {
    Leaf,
    Node(Vec<Tree>),
}

impl Tree {
    fn depth(&self) -> usize {
        match self {
            Self::Leaf => 0,
            Self::Node(children) => 1 + children.iter().map(Self::depth).max().unwrap_or(0),
        }
    }
}

fn tree(g: &mut Gen) -> Tree {
    if g.branch() { Tree::Node(g.nested(|g| g.vec(0..=4, tree))) } else { Tree::Leaf }
}

#[test]
fn recursive_value_shrinks_to_a_chain() {
    let values = shrinks_to("tree", |g| {
        let tree = g.draw(tree);
        assert!(tree.depth() < 3);
    });
    let chain = Tree::Node(vec![Tree::Node(vec![Tree::Node(vec![])])]);
    assert_eq!(values, [format!("{chain:#?}")]);
}

/// A property that reads many choices before failing on a small part of them: everything
/// that does not contribute to the failure must go.
#[test]
fn unrelated_choices_are_removed() {
    let values = shrinks_to("noise", |g| {
        for _ in 0..g.below(20) {
            g.int::<u64>();
        }
        let n = g.draw(tx0_testkit::Gen::int::<u8>);
        assert!(n < 100);
    });
    assert_eq!(values, ["100"]);
}

#[test]
fn shrinking_respects_its_budget() {
    let property = |g: &mut Gen| {
        let items = g.draw(|g| g.vec(0..=50, tx0_testkit::Gen::int::<u64>));
        assert!(items.len() < 5);
    };
    let unshrunk = find("budget", &Config { shrink_budget: 0, ..Config::new(100) }, property);
    assert_eq!(unshrunk.shrink_runs, 0);
    let shrunk = find("budget", &Config { shrink_budget: 10, ..Config::new(100) }, property);
    assert!(shrunk.shrink_runs <= 10);
    assert!(shrunk.choices.len() <= unshrunk.choices.len());
}
