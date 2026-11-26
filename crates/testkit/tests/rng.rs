use tx0_testkit::Rng;

/// Recorded seeds must replay forever, so the output is pinned.
#[test]
fn sequence_is_pinned() {
    let mut rng = Rng::new(0);
    let first: Vec<u64> = (0..3).map(|_| rng.next_u64()).collect();
    assert_eq!(first, PINNED);
}

const PINNED: [u64; 3] = [11_091_344_671_253_066_420, 13_793_997_310_169_335_082, 1_900_383_378_846_508_768];

#[test]
fn below_is_in_range_and_covers_it() {
    let mut rng = Rng::new(7);
    let mut seen = [false; 10];
    for _ in 0..10_000 {
        let x = rng.below(10);
        seen[usize::try_from(x).unwrap()] = true;
    }
    assert!(seen.iter().all(|s| *s));
}
