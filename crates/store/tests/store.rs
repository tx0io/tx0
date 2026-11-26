use std::fs;
use std::io::ErrorKind;
use std::sync::Arc;
use std::thread;

use tx0_store::Store;
use tx0_testkit::{Rng, TempDir, for_each_seed};

fn objects(dir: &TempDir) -> usize {
    fs::read_dir(dir.path().join("objects"))
        .unwrap()
        .map(|shard| fs::read_dir(shard.unwrap().path()).unwrap().count())
        .sum()
}

#[test]
fn round_trip_and_missing() {
    let dir = TempDir::new();
    let store = Store::open(dir.path()).unwrap();
    let name = store.put(b"hello").unwrap();
    assert_eq!(name, Store::name_of(b"hello"));
    assert_eq!(store.get(name).unwrap().as_deref(), Some(&b"hello"[..]));
    assert!(store.get(Store::name_of(b"other")).unwrap().is_none());
    assert!(store.contains(name));
}

#[test]
fn equal_content_is_stored_once() {
    let dir = TempDir::new();
    let store = Store::open(dir.path()).unwrap();
    store.put(b"x").unwrap();
    store.put(b"x").unwrap();
    store.put(b"").unwrap();
    assert_eq!(objects(&dir), 2);
}

#[test]
fn damaged_objects_are_reported() {
    let dir = TempDir::new();
    let store = Store::open(dir.path()).unwrap();
    let name = store.put(b"original").unwrap();
    let hex = name.to_hex();
    fs::write(dir.path().join("objects").join(&hex[..2]).join(&hex[2..]), b"tampered").unwrap();
    assert_eq!(store.get(name).unwrap_err().kind(), ErrorKind::InvalidData);
}

#[test]
fn concurrent_writers_agree() {
    let dir = TempDir::new();
    let store = Arc::new(Store::open(dir.path()).unwrap());
    let handles: Vec<_> = (0..8u64)
        .map(|t| {
            let store = Arc::clone(&store);
            thread::spawn(move || {
                let mut rng = Rng::new(t % 2);
                for _ in 0..200 {
                    let mut bytes = vec![0; rng.index(64)];
                    rng.fill(&mut bytes);
                    let name = store.put(&bytes).unwrap();
                    assert_eq!(store.get(name).unwrap().unwrap(), bytes);
                }
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap();
    }
    assert_eq!(fs::read_dir(dir.path().join("tmp")).unwrap().count(), 0, "no leftovers");
}

#[test]
fn random_contents_round_trip() {
    let dir = TempDir::new();
    let store = Store::open(dir.path()).unwrap();
    for_each_seed(200, |seed| {
        let mut rng = Rng::new(seed);
        let mut bytes = vec![0; rng.index(4096)];
        rng.fill(&mut bytes);
        let name = store.put(&bytes).unwrap();
        assert_eq!(store.get(name).unwrap().unwrap(), bytes);
    });
}
