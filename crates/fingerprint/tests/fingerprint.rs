#![allow(clippy::cast_possible_truncation)]

use std::collections::BTreeMap;

use tx0_fingerprint::{Fingerprint, StableHash, StableHasher};
use tx0_testkit::{Rng, cases};

fn fp<T: StableHash + ?Sized>(value: &T) -> Fingerprint {
    Fingerprint::of("test", value)
}

#[test]
fn domains_separate_equal_bytes() {
    assert_ne!(Fingerprint::of_bytes("a", b"x"), Fingerprint::of_bytes("b", b"x"));
}

#[test]
fn encoding_is_prefix_free() {
    assert_ne!(fp(&("ab", "c")), fp(&("a", "bc")));
    assert_ne!(fp(&vec![vec![1u8], vec![]]), fp(&vec![vec![], vec![1u8]]));
    assert_ne!(fp(&None::<u8>), fp(&Some(0u8)));
    assert_ne!(fp(&Ok::<u8, u8>(1)), fp(&Err::<u8, u8>(1)));
    assert_ne!(fp(&1u32), fp(&1u64));
}

#[test]
fn width_independent_integers() {
    assert_eq!(fp(&7usize), fp(&7u64));
    assert_eq!(fp(&-7isize), fp(&-7i64));
}

#[test]
fn map_order_does_not_matter() {
    let mut a = BTreeMap::new();
    let mut b = BTreeMap::new();
    for i in 0..100u32 {
        a.insert(i, i * 3);
        b.insert(99 - i, (99 - i) * 3);
    }
    assert_eq!(fp(&a), fp(&b));
}

#[test]
fn incremental_equals_one_shot() {
    let mut hasher = StableHasher::new("test");
    hasher.write(&1u8);
    hasher.write("two");
    assert_eq!(hasher.finish(), fp(&(1u8, "two")));
}

/// The encoding is part of every cache key. Changing it silently would make old caches
/// return wrong answers, so the exact values are pinned. If this test fails, the change
/// must come with a new domain version.
#[test]
fn encoding_is_pinned() {
    let value = (42u64, "tx0", vec![Some(true), None], -1i32);
    assert_eq!(fp(&value).to_hex(), "2d9a6a37432e37959d21d4af91808c4fe7e813c8cb67b5b61cfd13f02bacef3c",);
}

#[test]
fn hex_round_trip() {
    let mut rng = Rng::new(1);
    for _ in 0..cases(1_000) {
        let mut bytes = [0u8; 32];
        rng.fill(&mut bytes);
        let value = Fingerprint::from_bytes(bytes);
        assert_eq!(Fingerprint::from_hex(&value.to_hex()), Some(value));
    }
}

#[test]
fn hex_rejects_other_forms() {
    let hex = fp(&1u8).to_hex();
    assert!(Fingerprint::from_hex(&hex[..63]).is_none());
    assert!(Fingerprint::from_hex(&format!("{hex}0")).is_none());
    assert!(Fingerprint::from_hex(&hex.to_uppercase()).is_none());
    assert!(Fingerprint::from_hex(&"g".repeat(64)).is_none());
}

#[test]
fn random_unequal_values_have_unequal_fingerprints() {
    let mut rng = Rng::new(2);
    let mut seen = BTreeMap::new();
    for _ in 0..cases(20_000) {
        let len = rng.below(6) as usize;
        let value: Vec<u8> = (0..len).map(|_| rng.below(3) as u8).collect();
        let key = fp(&value);
        if let Some(previous) = seen.insert(key, value.clone()) {
            assert_eq!(previous, value, "collision");
        }
    }
}
