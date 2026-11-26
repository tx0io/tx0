//! Generators: ranges, distributions and the meaning of a choice stream.

use tx0_testkit::{Gen, check};

#[test]
fn same_seed_same_choices() {
    let draw = |seed| {
        let mut g = Gen::from_seed(seed);
        let _ = (g.int::<i64>(), g.string(0..=10), g.vec(0..=5, tx0_testkit::Gen::bool));
        g.choices().to_vec()
    };
    assert_eq!(draw(9), draw(9));
    assert_ne!(draw(9), draw(10));
}

#[test]
fn replay_reproduces_values() {
    check("replay_values", 500, |g| {
        let value = (g.int::<i32>(), g.string(0..=8), g.bytes(0..=8), g.char(), g.ratio(1, 3));
        let mut again = Gen::replay(g.choices());
        let replayed =
            (again.int::<i32>(), again.string(0..=8), again.bytes(0..=8), again.char(), again.ratio(1, 3));
        assert_eq!(replayed, value);
        assert_eq!(again.choices(), g.choices());
    });
}

#[test]
fn empty_stream_gives_the_simplest_values() {
    let mut g = Gen::replay(&[]);
    assert_eq!(g.int::<i64>(), 0);
    assert_eq!(g.int_in(5..=9u8), 5);
    assert_eq!(g.int_in(-9..=-5i8), -5);
    assert!(!g.bool());
    assert!(!g.branch());
    assert_eq!(g.vec(2..=9, tx0_testkit::Gen::int::<u8>), [0, 0]);
    assert_eq!(g.string(0..=9), "");
    assert_eq!(g.char(), 'a');
    assert_eq!(g.pick(&["first", "second"]), &"first");
    assert!(g.choices().is_empty());
}

#[test]
fn out_of_range_choices_are_reduced() {
    let mut g = Gen::replay(&[17, u64::MAX]);
    assert_eq!(g.below(10), 7);
    assert_eq!(g.below(u64::MAX), u64::MAX % u64::MAX);
    assert_eq!(g.choices(), [7, 0]);
}

#[test]
fn single_valued_choices_are_not_recorded() {
    let mut g = Gen::from_seed(3);
    assert_eq!(g.int_in(7..=7u32), 7);
    assert_eq!(*g.pick(&['x']), 'x');
    assert!(g.choices().is_empty());
}

#[test]
fn integers_stay_in_range_and_reach_both_bounds() {
    let mut g = Gen::from_seed(1);
    let mut seen = [false; 7];
    for _ in 0..2_000 {
        let n = g.int_in(-3..=3i8);
        seen[usize::try_from(n + 3).unwrap()] = true;
    }
    assert!(seen.iter().all(|s| *s));

    let (mut min, mut max) = (false, false);
    for _ in 0..20_000 {
        let n = g.int::<i8>();
        min |= n == i8::MIN;
        max |= n == i8::MAX;
    }
    assert!(min && max);
}

#[test]
fn integers_favour_small_magnitudes() {
    let mut g = Gen::from_seed(2);
    let small = (0..1_000).filter(|_| g.int::<u64>() < 1 << 16).count();
    assert!((150..450).contains(&small), "{small}");
}

#[test]
fn ratio_matches_its_probability() {
    let mut g = Gen::from_seed(4);
    let hits = (0..10_000).filter(|_| g.ratio(1, 4)).count();
    assert!((2_200..2_800).contains(&hits), "{hits}");
    assert!((0..100).all(|_| g.ratio(3, 3)));
    assert!((0..100).all(|_| !g.ratio(0, 3)));
}

#[test]
fn vectors_respect_their_length_range() {
    check("vec_len", 2_000, |g| {
        let min = g.index(10);
        let max = min + g.index(10);
        let items = g.vec(min..=max, tx0_testkit::Gen::int::<u8>);
        assert!((min..=max).contains(&items.len()));
        let text = g.string(min..=max);
        assert!((min..=max).contains(&text.chars().count()));
    });
}

#[test]
fn characters_cover_every_class() {
    let mut g = Gen::from_seed(5);
    let chars: Vec<char> = (0..4_000).map(|_| g.char()).collect();
    assert!(chars.iter().any(char::is_ascii_lowercase));
    assert!(chars.iter().any(char::is_ascii_punctuation));
    assert!(chars.iter().any(|&c| ('\u{800}'..='\u{ffff}').contains(&c)));
    assert!(chars.iter().any(|&c| c > '\u{ffff}'));
}

#[test]
fn recursion_is_bounded_by_depth() {
    fn depth(g: &mut Gen) -> u64 {
        if g.branch() { g.nested(|g| g.vec(1..=3, depth).into_iter().max().unwrap_or(0) + 1) } else { 0 }
    }
    let mut g = Gen::from_seed(6);
    let depths: Vec<u64> = (0..2_000).map(|_| depth(&mut g)).collect();
    assert!(depths.iter().all(|&d| d <= 6));
    assert!(depths.iter().any(|&d| d >= 3));
    assert_eq!(g.depth(), 0);
}

#[test]
fn every_stream_terminates() {
    let endless = vec![1u64; 200_000];
    let mut g = Gen::replay(&endless);
    let mut count = 0;
    while g.bool() {
        count += 1;
    }
    assert!(count < 1 << 17);
}
