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

/// The encoding of each kind of value, written out byte for byte: hashing a value must
/// equal hashing its encoding raw.
#[test]
fn every_implementation_follows_the_documented_encoding() {
    fn raw(bytes: &[u8]) -> Fingerprint {
        Fingerprint::of_bytes("test", bytes)
    }
    let le = |n: u64| n.to_le_bytes().to_vec();
    assert_eq!(fp(&0x0102u16), raw(&[2, 1]));
    assert_eq!(fp(&-2i8), raw(&[0xfe]));
    assert_eq!(fp(&-2i16), raw(&[0xfe, 0xff]));
    assert_eq!(fp(&1u128), raw(&1u128.to_le_bytes()));
    assert_eq!(fp(&-1i128), raw(&[0xff; 16]));
    assert_eq!(fp(&true), raw(&[1]));
    assert_eq!(fp(&false), raw(&[0]));
    assert_eq!(fp(&'é'), raw(&0xe9u32.to_le_bytes()));
    assert_eq!(fp(&()), raw(&[]));
    assert_eq!(fp("ab"), raw(&[le(2), b"ab".to_vec()].concat()));
    assert_eq!(fp(&String::from("ab")), fp("ab"));
    assert_eq!(fp(&[1u8, 2][..]), raw(&[le(2), vec![1, 2]].concat()));
    assert_eq!(fp(&[1u8, 2]), raw(&[1, 2]), "arrays have a fixed length and no prefix");
    assert_eq!(fp(&Some(3u8)), raw(&[1, 3]));
    assert_eq!(fp(&Ok::<u8, ()>(3)), raw(&[0, 3]));
    assert_eq!(fp(&Err::<(), u8>(3)), raw(&[1, 3]));
    let fingerprint = Fingerprint::from_bytes([9; 32]);
    assert_eq!(fp(&fingerprint), raw(&[9; 32]));
    assert_eq!(fp(&std::collections::BTreeSet::from([2u8, 1])), raw(&[le(2), vec![1, 2]].concat()));
    assert_eq!(fp(&BTreeMap::from([(1u8, 2u8)])), raw(&[le(1), vec![1, 2]].concat()));
    assert_eq!(fp(&(1u8, 2u8, 3u8, 4u8, 5u8, 6u8)), raw(&[1, 2, 3, 4, 5, 6]));
    assert_eq!(fp(&(1u8, 2u8, 3u8, 4u8, 5u8)), raw(&[1, 2, 3, 4, 5]));
    assert_eq!(fp(&(1u8, 2u8, 3u8, 4u8)), raw(&[1, 2, 3, 4]));
    assert_eq!(fp(&(1u8,)), raw(&[1]));
}

#[test]
fn wrappers_hash_like_what_they_wrap() {
    let value = vec![1u32, 2, 3];
    let expected = fp(&value);
    assert_eq!(fp(&&value), expected);
    assert_eq!(fp(&Box::new(value.clone())), expected);
    assert_eq!(fp(&std::rc::Rc::new(value.clone())), expected);
    assert_eq!(fp(&std::sync::Arc::new(value.clone())), expected);
    assert_eq!(fp(&value[..]), expected);
    let boxed: Box<str> = "x".into();
    assert_eq!(fp(&boxed), fp("x"));
}

#[test]
fn domains_are_separated_whatever_their_text() {
    let domains = ["", "a", "a ", "tx0 check analysis v1", "tx0 check analysis v2", "ä"];
    let mut seen = BTreeMap::new();
    for domain in domains {
        assert!(seen.insert(Fingerprint::of(domain, &0u8), domain).is_none(), "{domain:?}");
    }
    assert_eq!(StableHasher::new("").finish(), Fingerprint::of_bytes("", b""));
}

#[test]
fn forms_of_a_fingerprint_agree() {
    let mut bytes = [0u8; 32];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::try_from(i * 8).unwrap();
    }
    let value = Fingerprint::from_bytes(bytes);
    assert_eq!(value.as_bytes(), &bytes);
    let hex = value.to_hex();
    assert!(hex.starts_with("0008101820") && hex.ends_with("f8"));
    assert_eq!(value.to_string(), hex);
    assert_eq!(format!("{value:?}"), format!("Fingerprint({})", &hex[..12]));
    assert_eq!(format!("{:?}", StableHasher::new("x")), "StableHasher");
    assert!(Fingerprint::from_bytes([0; 32]) < Fingerprint::from_bytes([1; 32]), "ordered by bytes");
    assert!(Fingerprint::from_hex("").is_none());
    assert!(Fingerprint::from_hex(&"é".repeat(32)).is_none(), "64 bytes that are not digits");
}

#[test]
fn raw_writes_concatenate() {
    let mut rng = Rng::new(3);
    for _ in 0..cases(200) {
        let len = rng.below(40) as usize;
        let mut bytes = vec![0u8; len];
        rng.fill(&mut bytes);
        let split = rng.below(len as u64 + 1) as usize;
        let mut hasher = StableHasher::new("test");
        hasher.write_raw(&bytes[..split]);
        hasher.write_raw(&bytes[split..]);
        assert_eq!(hasher.finish(), Fingerprint::of_bytes("test", &bytes), "raw writes concatenate");
    }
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
