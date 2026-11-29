#![allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::Instant;

use tx0_fingerprint::Fingerprint;
use tx0_store::{Config, SegmentReader, SegmentStore};
use tx0_testkit::{Rng, TempDir, cases, cases_heavy, for_each_seed};

fn config(segment_size: u64) -> Config {
    Config { segment_size, budget: u64::MAX }
}

fn random_bytes(rng: &mut Rng, max: usize) -> Vec<u8> {
    let mut bytes = vec![0; rng.index(max + 1)];
    rng.fill(&mut bytes);
    bytes
}

fn random_name(rng: &mut Rng) -> Fingerprint {
    let mut bytes = [0; 32];
    rng.fill(&mut bytes);
    Fingerprint::from_bytes(bytes)
}

/// Deterministic content of object `i`, for tests that share objects between threads.
fn content(i: usize) -> Vec<u8> {
    let mut rng = Rng::new(i as u64);
    random_bytes(&mut rng, 600)
}

/// All files under `root`, sorted, relative to it.
fn files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for dir in ["segments", "marks"] {
        let Ok(items) = fs::read_dir(root.join(dir)) else { continue };
        for item in items {
            out.push(Path::new(dir).join(item.unwrap().file_name()));
        }
    }
    out.sort();
    out
}

fn copy_store(from: &Path, to: &Path) {
    for dir in ["segments", "marks"] {
        fs::create_dir_all(to.join(dir)).unwrap();
    }
    for file in files(from) {
        fs::copy(from.join(&file), to.join(&file)).unwrap();
    }
}

fn segment_files(root: &Path, extension: &str) -> Vec<PathBuf> {
    files(root)
        .into_iter()
        .filter(|f| f.extension().is_some_and(|e| e == extension))
        .map(|f| root.join(f))
        .collect()
}

/// Checks that every object the store returns is the one stored under its name, and returns
/// the names it has.
fn present(store: &SegmentStore, known: &BTreeMap<Fingerprint, Vec<u8>>) -> BTreeSet<Fingerprint> {
    let mut found = BTreeSet::new();
    for (name, bytes) in known {
        if let Some(got) = store.get(*name).unwrap() {
            assert_eq!(&got, bytes, "wrong bytes for {name}");
            found.insert(*name);
        }
    }
    found
}

#[test]
fn round_trip_and_missing() {
    let dir = TempDir::new();
    let store = SegmentStore::open(dir.path(), Config::default()).unwrap();
    let name = store.put(b"hello").unwrap();
    assert_eq!(name, SegmentStore::name_of(b"hello"));
    assert_eq!(store.get(name).unwrap().as_deref(), Some(&b"hello"[..]));
    assert!(store.contains(name));
    assert!(store.get(SegmentStore::name_of(b"other")).unwrap().is_none());

    let chosen = Fingerprint::from_bytes([7; 32]);
    store.insert(chosen, b"first").unwrap();
    store.insert(chosen, b"second").unwrap();
    assert_eq!(store.get(chosen).unwrap().as_deref(), Some(&b"first"[..]));
    assert_eq!(store.put(b"").unwrap(), SegmentStore::name_of(b""));
    assert_eq!(store.get(SegmentStore::name_of(b"")).unwrap().as_deref(), Some(&b""[..]));
    assert_eq!(store.stats().objects, 3);
}

#[test]
fn for_each_gives_every_object_once_with_its_bytes() {
    for_each_seed(cases(16), |seed| {
        let mut rng = Rng::new(seed);
        let dir = TempDir::new();
        let mut known = BTreeMap::new();
        {
            // Small segments, so most objects are sealed and some are not.
            let store = SegmentStore::open(dir.path(), config(2_000)).unwrap();
            for _ in 0..rng.below(120) {
                let bytes = random_bytes(&mut rng, 300);
                let name = random_name(&mut rng);
                store.insert(name, &bytes).unwrap();
                known.insert(name, bytes);
            }
            if rng.chance(1, 2) {
                // Read some, then collect: what is left lies in old and new segments.
                for name in known.keys().step_by(3) {
                    store.get(*name).unwrap();
                }
                store.collect(store.stats().bytes / 2).unwrap();
                known.retain(|name, _| store.contains(*name));
            }
            store.sync().unwrap();
        }
        let reader = SegmentReader::open(dir.path()).unwrap();
        let mut found = BTreeMap::new();
        let count = reader
            .for_each(|name, bytes| {
                assert!(found.insert(name, bytes.to_vec()).is_none(), "{name} given twice");
                Ok(())
            })
            .unwrap();
        assert_eq!(count, found.len() as u64);
        assert_eq!(found, known);
    });
}

#[test]
fn equal_content_is_stored_once() {
    let dir = TempDir::new();
    let store = SegmentStore::open(dir.path(), Config::default()).unwrap();
    store.put(b"same").unwrap();
    let bytes = store.stats().bytes;
    store.put(b"same").unwrap();
    assert_eq!(store.stats().bytes, bytes);
    assert_eq!(store.stats().objects, 1);
}

#[test]
fn objects_survive_reopen_across_segments() {
    let dir = TempDir::new();
    let mut rng = Rng::new(1);
    let mut known = BTreeMap::new();
    {
        let store = SegmentStore::open(dir.path(), config(2048)).unwrap();
        for _ in 0..300 {
            let bytes = random_bytes(&mut rng, 300);
            known.insert(store.put(&bytes).unwrap(), bytes);
        }
        // One object larger than a segment gets a segment of its own.
        let large = random_bytes(&mut rng, 10_000);
        known.insert(store.put(&large).unwrap(), large);
        assert!(store.stats().segments > 10);
    }
    let store = SegmentStore::open(dir.path(), config(2048)).unwrap();
    assert_eq!(present(&store, &known).len(), known.len());
    assert_eq!(store.stats().objects, known.len() as u64);
    let reader = SegmentReader::open(dir.path()).unwrap();
    assert_eq!(reader.stats(), store.stats());
}

#[test]
fn writers_share_a_store() {
    let dir = TempDir::new();
    let first = SegmentStore::open(dir.path(), config(4096)).unwrap();
    let second = SegmentStore::open(dir.path(), config(4096)).unwrap();
    let a: Vec<_> = (0..100).map(|i| first.put(&content(i)).unwrap()).collect();
    let b: Vec<_> = (100..200).map(|i| second.put(&content(i)).unwrap()).collect();
    assert!(a.iter().all(|name| first.contains(*name)) && b.iter().all(|name| second.contains(*name)));
    // Each sees what the other wrote out once it looks again.
    first.sync().unwrap();
    second.sync().unwrap();
    first.refresh().unwrap();
    second.refresh().unwrap();
    for (i, name) in a.iter().chain(&b).enumerate() {
        assert_eq!(first.get(*name).unwrap(), Some(content(i)));
        assert_eq!(second.get(*name).unwrap(), Some(content(i)));
    }
    let reader = SegmentReader::open(dir.path()).unwrap();
    assert_eq!(reader.stats().objects, 200);
    drop((first, second));
    let store = SegmentStore::open(dir.path(), config(4096)).unwrap();
    assert_eq!(store.stats().objects, 200);
    // The next writer takes over a segment instead of starting one.
    let segments = segment_files(dir.path(), "seg").len();
    store.put(b"one more").unwrap();
    assert_eq!(segment_files(dir.path(), "seg").len(), segments);
}

#[test]
fn a_store_that_cannot_be_written_can_be_read() {
    let dir = TempDir::new();
    let names: Vec<_> = {
        let store = SegmentStore::open(dir.path(), config(4096)).unwrap();
        (0..50).map(|i| store.put(&content(i)).unwrap()).collect()
    };
    let missing = SegmentReader::open(&dir.path().join("nowhere")).unwrap();
    assert_eq!(missing.stats(), tx0_store::Stats::default());
    assert!(!dir.path().join("nowhere").exists(), "a reader creates nothing");
    let reader = SegmentReader::open(dir.path()).unwrap();
    for (i, name) in names.iter().enumerate() {
        assert_eq!(reader.get(*name).unwrap(), Some(content(i)));
    }
}

/// A store whose directory this user may not read is an error that names it, never an empty
/// store: on Windows, where a file being removed is refused like an unreadable one, only the
/// files of a store count as gone when refused, not its directories.
#[cfg(windows)]
#[test]
fn a_store_directory_that_cannot_be_read_is_an_error() {
    let dir = TempDir::new();
    let name = SegmentStore::open(dir.path(), config(4096)).unwrap().put(b"kept").unwrap();
    let segments = dir.path().join("segments");
    let user = std::env::var("USERNAME").unwrap();
    let icacls = |args: &[&str]| {
        let out = std::process::Command::new("icacls").arg(&segments).args(args).output().unwrap();
        assert!(out.status.success(), "icacls {args:?}: {}", String::from_utf8_lossy(&out.stdout));
    };
    icacls(&["/deny", &format!("{user}:(OI)(CI)(RX)")]);
    let denied = SegmentStore::open(dir.path(), config(4096)).map(drop);
    let reader = SegmentReader::open(dir.path()).map(drop);
    icacls(&["/remove:d", &user]);
    let error = denied.unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied, "{error}");
    assert!(error.to_string().contains("segments"), "{error}");
    assert_eq!(reader.unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);
    let store = SegmentStore::open(dir.path(), config(4096)).unwrap();
    assert_eq!(store.get(name).unwrap().as_deref(), Some(&b"kept"[..]));
}

/// The model: exactly the objects the store holds, and what is pinned.
struct Model {
    objects: BTreeMap<Fingerprint, Vec<u8>>,
    /// Every name ever stored, so that absent ones are checked as well.
    ever: BTreeSet<Fingerprint>,
    pinned: BTreeSet<Fingerprint>,
}

impl Model {
    fn check(&self, store: &SegmentStore) {
        for name in &self.ever {
            assert_eq!(store.get(*name).unwrap().as_ref(), self.objects.get(name), "object {name}");
        }
        assert_eq!(store.stats().objects, self.objects.len() as u64);
    }

    fn some_name(&self, rng: &mut Rng) -> Option<Fingerprint> {
        let names: Vec<_> = self.ever.iter().copied().collect();
        (!names.is_empty()).then(|| *rng.pick(&names))
    }
}

#[test]
fn random_operations_match_a_model() {
    for_each_seed(cases_heavy(60), |seed| {
        let mut rng = Rng::new(seed);
        let dir = TempDir::new();
        let segment_size = *rng.pick(&[200, 1000, 5000]);
        let config = config(segment_size);
        let mut store = SegmentStore::open(dir.path(), config).unwrap();
        let mut model = Model { objects: BTreeMap::new(), ever: BTreeSet::new(), pinned: BTreeSet::new() };
        for _ in 0..rng.below(200) {
            match rng.below(100) {
                0..40 => {
                    let max = if rng.chance(1, 20) { 3 * segment_size as usize } else { 120 };
                    let bytes = random_bytes(&mut rng, max);
                    let name = store.put(&bytes).unwrap();
                    // An insert may have taken this name after the object was collected.
                    model.objects.entry(name).or_insert(bytes);
                    model.ever.insert(name);
                }
                40..45 => {
                    let name = if rng.chance(1, 2) { model.some_name(&mut rng) } else { None };
                    let name = name.unwrap_or_else(|| random_name(&mut rng));
                    let bytes = random_bytes(&mut rng, 50);
                    store.insert(name, &bytes).unwrap();
                    // A present name keeps its object; a collected one may be reused.
                    model.objects.entry(name).or_insert(bytes);
                    model.ever.insert(name);
                }
                45..70 => {
                    if let Some(name) = model.some_name(&mut rng) {
                        assert_eq!(store.get(name).unwrap().as_ref(), model.objects.get(&name));
                    }
                    assert!(store.get(random_name(&mut rng)).unwrap().is_none());
                }
                70..78 => {
                    if let Some(name) = model.some_name(&mut rng) {
                        assert_eq!(store.pin(name), model.objects.contains_key(&name));
                        model.pinned.insert(name);
                    }
                }
                78..82 => {
                    if let Some(name) = model.some_name(&mut rng) {
                        store.unpin(name);
                        model.pinned.remove(&name);
                    }
                }
                82..90 => {
                    let budget = rng.below(store.stats().bytes + 1);
                    let before: BTreeSet<_> = model.objects.keys().copied().collect();
                    let collected = store.collect(budget).unwrap();
                    model.objects.retain(|name, _| store.contains(*name));
                    for name in model.pinned.intersection(&before) {
                        assert!(model.objects.contains_key(name), "pinned object {name} was collected");
                    }
                    assert_eq!(collected.dropped, (before.len() - model.objects.len()) as u64);
                }
                90..95 => {
                    drop(store);
                    store = SegmentStore::open(dir.path(), config).unwrap();
                    model.pinned.clear();
                }
                95..98 => store.sync().unwrap(),
                _ => {
                    // Others see what a handle wrote out.
                    store.sync().unwrap();
                    let reader = SegmentReader::open(dir.path()).unwrap();
                    for (name, bytes) in &model.objects {
                        assert_eq!(reader.get(*name).unwrap().as_ref(), Some(bytes));
                    }
                }
            }
        }
        model.check(&store);
        drop(store);
        model.check(&SegmentStore::open(dir.path(), config).unwrap());
    });
}

/// A small store with sealed segments, index files, a marks file and an active segment.
fn small_store(dir: &Path, rng: &mut Rng, objects: usize) -> BTreeMap<Fingerprint, Vec<u8>> {
    let store = SegmentStore::open(dir, config(400)).unwrap();
    let mut known = BTreeMap::new();
    for _ in 0..objects {
        let bytes = random_bytes(rng, 90);
        known.insert(store.put(&bytes).unwrap(), bytes);
    }
    for name in known.keys().step_by(2) {
        store.get(*name).unwrap();
    }
    known
}

/// Opens a damaged copy and checks it: nothing wrong is returned, and the store keeps
/// working and keeps what it has across a reopen. Writing repairs what it can, such as a
/// segment whose sidecar was cut, so objects may come back, but none goes. Returns the names
/// present after the reopen.
fn open_damaged(root: &Path, known: &BTreeMap<Fingerprint, Vec<u8>>) -> BTreeSet<Fingerprint> {
    let reader = SegmentReader::open(root).unwrap();
    for (name, bytes) in known {
        if let Some(got) = reader.get(*name).unwrap() {
            assert_eq!(&got, bytes);
        }
    }
    let store = SegmentStore::open(root, config(400)).unwrap();
    let found = present(&store, known);
    let extra = store.put(b"written after the damage").unwrap();
    drop(store);
    let store = SegmentStore::open(root, config(400)).unwrap();
    let after = present(&store, known);
    assert!(found.is_subset(&after), "objects were lost across a clean reopen");
    assert!(store.contains(extra));
    drop(store);
    let store = SegmentStore::open(root, config(400)).unwrap();
    assert_eq!(present(&store, known), after, "objects changed across a second reopen");
    drop(reader);
    after
}

#[test]
fn truncation_at_every_offset_never_returns_wrong_data() {
    let dir = TempDir::new();
    let original = dir.path().join("original");
    let known = small_store(&original, &mut Rng::new(7), 12);
    let all: BTreeSet<_> = known.keys().copied().collect();
    let names = files(&original);
    assert!(names.iter().any(|f| f.extension().is_some_and(|e| e == "idx")));
    assert!(names.iter().any(|f| f.starts_with("marks")));
    for file in &names {
        let len = fs::metadata(original.join(file)).unwrap().len();
        let mut previous = 0;
        for offset in 0..=len {
            let copy = dir.path().join(format!("copy-{offset}"));
            copy_store(&original, &copy);
            fs::OpenOptions::new().write(true).open(copy.join(file)).unwrap().set_len(offset).unwrap();
            let found = open_damaged(&copy, &known);
            if file.extension().is_some_and(|e| e == "seg") && offset < len {
                assert!(found.len() >= previous, "{}: a longer prefix lost objects", file.display());
                previous = found.len();
            } else {
                assert_eq!(found, all, "{} cut at {offset} lost objects", file.display());
            }
            fs::remove_dir_all(&copy).unwrap();
        }
    }
}

/// Damages a few files of a small store at random, five times over, and opens each copy.
fn random_damage(seed: u64) {
    let mut rng = Rng::new(seed);
    let dir = TempDir::new();
    let original = dir.path().join("original");
    let objects = 5 + rng.index(60);
    let known = small_store(&original, &mut rng, objects);
    for _ in 0..5 {
        let copy = dir.path().join("copy");
        copy_store(&original, &copy);
        let names = files(&copy);
        for _ in 0..=rng.below(3) {
            let path = copy.join(rng.pick(&names));
            let mut bytes = fs::read(&path).unwrap();
            if bytes.is_empty() {
                continue;
            }
            if rng.chance(1, 2) {
                bytes.truncate(rng.index(bytes.len()));
            } else {
                let at = rng.index(bytes.len());
                bytes[at] ^= 1 << rng.below(8);
            }
            fs::write(&path, bytes).unwrap();
        }
        open_damaged(&copy, &known);
        fs::remove_dir_all(&copy).unwrap();
    }
}

#[test]
fn random_damage_never_returns_wrong_data() {
    for_each_seed(cases_heavy(40), random_damage);
}

/// A segment whose sidecar was cut and one of whose records was damaged was sealed with only
/// the records before the damaged one, though readers had found the later ones.
#[test]
fn sealing_a_damaged_segment_keeps_the_records_after_the_damage() {
    random_damage(146);
}

/// Damaged runs over segments whose header was damaged as well: the rebuilt run left such a
/// segment out, so its records were lost, and the damaged run stayed in use and was merged
/// again, without end.
#[test]
fn rebuilding_a_run_keeps_the_segments_whose_header_is_damaged() {
    random_damage(7093);
    random_damage(8843);
}

/// A run whose table of segments was damaged claimed the segment being written, and every
/// object stored in it was a miss.
#[test]
fn a_run_claims_only_the_segments_its_name_gives() {
    random_damage(6491);
    random_damage(14095);
}

#[test]
fn damaged_runs_fall_back_to_scanning_and_are_rebuilt() {
    let dir = TempDir::new();
    let root = dir.path();
    let known = small_store(root, &mut Rng::new(3), 200);
    let runs = segment_files(root, "idx");
    assert!(runs.len() >= 3, "{runs:?}");
    let pristine: Vec<Vec<u8>> = runs.iter().map(|p| fs::read(p).unwrap()).collect();

    fs::remove_file(&runs[0]).unwrap();
    fs::write(&runs[1], b"not a run").unwrap();
    // A valid run under the wrong name.
    fs::write(&runs[2], &pristine[0]).unwrap();
    if let Some(run) = runs.get(3) {
        // Damage an entry's name: that object is a miss until the run is rebuilt.
        let mut flipped = pristine[3].clone();
        flipped[24 + 24 + 3] ^= 4;
        fs::write(run, &flipped).unwrap();
    }

    // Segments without a usable run are scanned.
    let reader = SegmentReader::open(root).unwrap();
    assert!(present_in(&reader, &known).len() >= known.len() - 1);
    let store = SegmentStore::open(root, config(400)).unwrap();
    store.verify().unwrap();
    assert_eq!(present(&store, &known).len(), known.len());
    drop(store);
    let store = SegmentStore::open(root, config(400)).unwrap();
    assert_eq!(present(&store, &known).len(), known.len());
    let runs = segment_files(root, "idx");
    assert!(runs.len() <= 6, "runs are merged: {runs:?}");
}

fn present_in(reader: &SegmentReader, known: &BTreeMap<Fingerprint, Vec<u8>>) -> BTreeSet<Fingerprint> {
    known
        .iter()
        .filter(|(name, bytes)| reader.get(**name).unwrap().inspect(|got| assert_eq!(got, *bytes)).is_some())
        .map(|(name, _)| *name)
        .collect()
}

#[test]
fn damaged_records_are_misses_and_can_be_stored_again() {
    let dir = TempDir::new();
    let root = dir.path();
    let store = SegmentStore::open(root, config(1 << 20)).unwrap();
    let names: Vec<_> = (0..3).map(|i| store.put(&content(i)).unwrap()).collect();
    store.sync().unwrap();
    let segment = segment_files(root, "seg").pop().unwrap();
    let mut bytes = fs::read(&segment).unwrap();
    // The payload of the second record.
    let at = 16 + 56 + content(0).len() + 40 + 1;
    bytes[at] ^= 0x10;
    fs::write(&segment, bytes).unwrap();

    assert_eq!(store.get(names[0]).unwrap(), Some(content(0)));
    assert_eq!(store.get(names[1]).unwrap(), None);
    assert!(!store.contains(names[1]));
    assert_eq!(store.get(names[2]).unwrap(), Some(content(2)));
    store.put(&content(1)).unwrap();
    assert_eq!(store.get(names[1]).unwrap(), Some(content(1)));
}

#[test]
fn collection_keeps_read_objects_and_meets_the_budget() {
    let dir = TempDir::new();
    let store = SegmentStore::open(dir.path(), config(4096)).unwrap();
    let names: Vec<_> = (0..300).map(|i| store.put(&content(i)).unwrap()).collect();
    let read: BTreeSet<_> = names.iter().step_by(5).copied().collect();
    for name in &read {
        assert!(store.get(*name).unwrap().is_some());
    }
    let budget = store.stats().bytes / 2;
    let collected = store.collect(budget).unwrap();
    assert!(store.stats().bytes <= budget);
    assert!(collected.segments > 0 && collected.dropped > 0);
    for name in &read {
        assert!(store.contains(*name), "a read object was collected");
    }
    let gone = names.iter().filter(|name| !store.contains(**name)).count() as u64;
    assert_eq!(gone, collected.dropped);
}

#[test]
fn collection_without_reads_or_pins_leaves_only_the_active_segment() {
    for_each_seed(cases_heavy(30), |seed| {
        let mut rng = Rng::new(seed);
        let dir = TempDir::new();
        let segment_size = 500 + rng.below(3000);
        let store = SegmentStore::open(dir.path(), config(segment_size)).unwrap();
        for _ in 0..rng.below(300) {
            store.put(&random_bytes(&mut rng, 400)).unwrap();
        }
        store.collect(0).unwrap();
        assert_eq!(store.stats().segments, 1);
        assert!(store.stats().bytes <= segment_size.max(16 + 56 + 400));
    });
}

#[test]
fn collection_respects_pins_and_budget() {
    for_each_seed(cases_heavy(30), |seed| {
        let mut rng = Rng::new(seed);
        let dir = TempDir::new();
        let segment_size = 1000 + rng.below(3000);
        let store = SegmentStore::open(dir.path(), config(segment_size)).unwrap();
        let mut known = BTreeMap::new();
        for _ in 0..50 + rng.below(300) {
            let bytes = random_bytes(&mut rng, 300);
            known.insert(store.put(&bytes).unwrap(), bytes);
        }
        let names: Vec<_> = known.keys().copied().collect();
        let pinned: BTreeSet<_> = names.iter().filter(|_| rng.chance(1, 8)).copied().collect();
        for name in &pinned {
            assert!(store.pin(*name));
        }
        for name in names.iter().filter(|_| rng.chance(1, 3)) {
            store.get(*name).unwrap();
        }
        let budget = rng.below(store.stats().bytes);
        store.collect(budget).unwrap();
        let found = present(&store, &known);
        assert!(pinned.is_subset(&found), "a pinned object was collected");
        // What exceeds the budget is the active segment and the pinned objects.
        let pinned_bytes: u64 = pinned.iter().map(|name| 56 + 48 + known[name].len() as u64).sum();
        // Per segment: header, run framing, and the space a record too large to fit
        // leaves unused.
        let slack = 2 * segment_size + (16 + 80 + 356) * store.stats().segments;
        assert!(store.stats().bytes <= budget.max(pinned_bytes + slack), "seed {seed}: {:?}", store.stats());
    });
}

#[test]
fn read_marks_survive_reopen() {
    let dir = TempDir::new();
    let names: Vec<_>;
    {
        let store = SegmentStore::open(dir.path(), config(4096)).unwrap();
        names = (0..200).map(|i| store.put(&content(i)).unwrap()).collect();
    }
    {
        let store = SegmentStore::open(dir.path(), config(4096)).unwrap();
        for name in names.iter().step_by(4) {
            store.get(*name).unwrap();
        }
    }
    let store = SegmentStore::open(dir.path(), config(4096)).unwrap();
    store.collect(store.stats().bytes / 2).unwrap();
    for name in names.iter().step_by(4) {
        assert!(store.contains(*name));
    }
    assert!(store.stats().objects < 150);
}

#[test]
fn reads_through_a_reader_count_for_collection() {
    let dir = TempDir::new();
    let store = SegmentStore::open(dir.path(), config(4096)).unwrap();
    let names: Vec<_> = (0..200).map(|i| store.put(&content(i)).unwrap()).collect();
    store.sync().unwrap();
    let reader = SegmentReader::open(dir.path()).unwrap();
    for name in names.iter().step_by(3) {
        assert!(reader.get(*name).unwrap().is_some());
    }
    drop(reader);
    store.collect(store.stats().bytes / 2).unwrap();
    for name in names.iter().step_by(3) {
        assert!(store.contains(*name), "a read through a reader was not counted");
    }
}

#[test]
fn a_reader_follows_the_writer() {
    let dir = TempDir::new();
    let store = SegmentStore::open(dir.path(), config(1024)).unwrap();
    let reader = SegmentReader::open(dir.path()).unwrap();
    let mut names = Vec::new();
    for round in 0..5 {
        for i in round * 40..round * 40 + 40 {
            names.push((i, store.put(&content(i)).unwrap()));
        }
        assert!(!reader.contains(names.last().unwrap().1));
        store.sync().unwrap();
        reader.refresh().unwrap();
        for &(i, name) in &names {
            assert_eq!(reader.get(name).unwrap(), Some(content(i)));
        }
        store.collect(store.stats().bytes / 2).unwrap();
        reader.refresh().unwrap();
        assert_eq!(reader.stats().objects, store.stats().objects);
        names.retain(|&(_, name)| store.contains(name));
    }
}

#[test]
fn automatic_collection_keeps_the_store_near_its_budget() {
    let dir = TempDir::new();
    let config = Config { segment_size: 8192, budget: 64 << 10 };
    let store = SegmentStore::open(dir.path(), config).unwrap();
    let mut rng = Rng::new(5);
    for _ in 0..3000 {
        store.put(&random_bytes(&mut rng, 200)).unwrap();
        assert!(store.stats().bytes <= config.budget + config.segment_size + 300);
    }
}

#[test]
fn concurrent_readers_see_correct_objects_while_a_writer_collects() {
    const OBJECTS: usize = 3000;
    let dir = TempDir::new();
    let store = Arc::new(SegmentStore::open(dir.path(), config(16 << 10)).unwrap());
    let published = Arc::new(AtomicUsize::new(0));
    let done = Arc::new(AtomicBool::new(false));
    let start = Arc::new(Barrier::new(5));
    let names: Arc<Vec<Fingerprint>> =
        Arc::new((0..OBJECTS).map(|i| SegmentStore::name_of(&content(i))).collect());

    let writer = {
        let (store, published, start) = (Arc::clone(&store), Arc::clone(&published), Arc::clone(&start));
        thread::spawn(move || {
            start.wait();
            for i in 0..OBJECTS {
                let name = store.put(&content(i)).unwrap();
                if i.is_multiple_of(10) {
                    assert!(store.pin(name));
                }
                published.store(i + 1, Ordering::Release);
                if i % 400 == 399 {
                    store.collect(store.stats().bytes / 2).unwrap();
                }
            }
        })
    };
    let readers: Vec<_> = (0..4u64)
        .map(|t| {
            let (store, published, done, start, names) = (
                Arc::clone(&store),
                Arc::clone(&published),
                Arc::clone(&done),
                Arc::clone(&start),
                Arc::clone(&names),
            );
            let root = dir.path().to_owned();
            thread::spawn(move || {
                let mut rng = Rng::new(t);
                let reader = SegmentReader::open(&root).unwrap();
                start.wait();
                let mut hits = 0;
                while !done.load(Ordering::Acquire) {
                    let count = published.load(Ordering::Acquire);
                    if count == 0 {
                        continue;
                    }
                    let i = rng.index(count);
                    let got = store.get(names[i]).unwrap();
                    if i.is_multiple_of(10) {
                        assert!(got.is_some(), "pinned object {i} is missing");
                    }
                    if let Some(bytes) = got {
                        assert_eq!(bytes, content(i));
                        hits += 1;
                    }
                    if let Some(bytes) = reader.get(names[i]).unwrap() {
                        assert_eq!(bytes, content(i));
                    }
                    if rng.chance(1, 200) {
                        reader.refresh().unwrap();
                    }
                }
                hits
            })
        })
        .collect();
    writer.join().unwrap();
    done.store(true, Ordering::Release);
    for reader in readers {
        assert!(reader.join().unwrap() > 0);
    }
}

/// Several handles write, read, seal, merge, collect and reopen at once, each in its own
/// thread. No read returns wrong bytes, and without collections nothing written is lost.
#[test]
fn concurrent_writers_never_return_wrong_bytes_and_lose_nothing_uncollected() {
    for_each_seed(cases_heavy(12), |seed| {
        let mut rng = Rng::new(seed);
        let dir = TempDir::new();
        let threads = 2 + rng.index(3);
        let collecting = rng.chance(1, 2);
        let segment_size = *rng.pick(&[600, 2000, 8000]);
        let start = Arc::new(Barrier::new(threads));
        // Objects are numbered: thread t writes t, t + threads, t + 2 * threads, ...
        let written = Arc::new(AtomicUsize::new(0));
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                let (root, start, written) =
                    (dir.path().to_owned(), Arc::clone(&start), Arc::clone(&written));
                let mut rng = Rng::new(seed * 31 + t as u64);
                thread::spawn(move || {
                    let mut store = SegmentStore::open(&root, config(segment_size)).unwrap();
                    let mut mine = Vec::new();
                    start.wait();
                    for step in 0..150 {
                        match rng.below(100) {
                            0..50 => {
                                let i = t + threads * step;
                                assert_eq!(
                                    store.put(&content(i)).unwrap(),
                                    SegmentStore::name_of(&content(i))
                                );
                                mine.push(i);
                                written.fetch_max(i + 1, Ordering::Relaxed);
                            }
                            50..80 => {
                                let i = rng.index(written.load(Ordering::Relaxed).max(1));
                                if let Some(bytes) = store.get(SegmentStore::name_of(&content(i))).unwrap() {
                                    assert_eq!(bytes, content(i), "wrong bytes for object {i}");
                                }
                            }
                            80..86 => store.sync().unwrap(),
                            86..92 => store.refresh().unwrap(),
                            92..95 if collecting => {
                                store.collect(store.stats().bytes / 2).unwrap();
                            }
                            95..98 => {
                                drop(store);
                                store = SegmentStore::open(&root, config(segment_size)).unwrap();
                            }
                            _ => {
                                if let Some(&i) = mine.last() {
                                    assert!(collecting || store.contains(SegmentStore::name_of(&content(i))));
                                }
                            }
                        }
                    }
                    mine
                })
            })
            .collect();
        let mine: Vec<usize> = handles.into_iter().flat_map(|h| h.join().unwrap()).collect();
        let store = SegmentStore::open(dir.path(), config(segment_size)).unwrap();
        let mut present = 0;
        for &i in &mine {
            match store.get(SegmentStore::name_of(&content(i))).unwrap() {
                Some(bytes) => {
                    assert_eq!(bytes, content(i));
                    present += 1;
                }
                None => assert!(collecting, "seed {seed}: object {i} was lost"),
            }
        }
        // Equal contents are one object.
        let distinct: BTreeSet<_> = mine.iter().map(|&i| SegmentStore::name_of(&content(i))).collect();
        assert!(store.stats().objects <= distinct.len() as u64);
        if !collecting {
            assert_eq!(store.stats().objects, distinct.len() as u64);
        }
        store.verify().unwrap();
        let after = mine
            .iter()
            .filter(|&&i| store.get(SegmentStore::name_of(&content(i))).unwrap().is_some())
            .count();
        assert_eq!(after, present, "maintenance changed what is present");
    });
}

/// A record in the segment format, as the writer would encode it.
fn encode_record(name: Fingerprint, payload: &[u8]) -> Vec<u8> {
    let len = (payload.len() as u64).to_le_bytes();
    let mut hasher = tx0_fingerprint::StableHasher::new("tx0 segment record v1");
    hasher.write_raw(name.as_bytes());
    hasher.write_raw(&len);
    hasher.write_raw(payload);
    [name.as_bytes(), &len[..], payload, &hasher.finish().as_bytes()[..16]].concat()
}

#[test]
fn recovery_never_rewrites_what_a_reader_has_read() {
    let dir = TempDir::new();
    let root = dir.path();
    let store = SegmentStore::open(root, config(1 << 20)).unwrap();
    let names: Vec<_> = (0..4).map(|i| store.put(&content(i)).unwrap()).collect();
    let reader = SegmentReader::open(root).unwrap();
    let known_end = 16 + (0..4).map(|i| 56 + content(i).len()).sum::<usize>();
    drop(store);

    // Damage the first record, so that recovery finds no valid record at all.
    let segment = segment_files(root, "seg").pop().unwrap();
    let mut bytes = fs::read(&segment).unwrap();
    bytes[16 + 40] ^= 1;
    fs::write(&segment, &bytes).unwrap();

    // An object whose payload holds a forged record exactly where the reader would resume if
    // recovery had cut the segment and appended over it.
    let mut payload = vec![0; known_end - 16 - 40];
    payload.extend_from_slice(&encode_record(SegmentStore::name_of(b"good"), b"evil"));
    let store = SegmentStore::open(root, config(1 << 20)).unwrap();
    let name = store.put(&payload).unwrap();
    store.sync().unwrap();

    reader.refresh().unwrap();
    assert_eq!(reader.get(SegmentStore::name_of(b"good")).unwrap(), None);
    assert_eq!(reader.get(name).unwrap(), Some(payload));
    for (i, name) in names.iter().enumerate().skip(1) {
        assert_eq!(reader.get(*name).unwrap(), Some(content(i)));
    }
}

#[test]
fn collection_keeps_pinned_objects_after_damage_while_open() {
    let dir = TempDir::new();
    let root = dir.path();
    let store = SegmentStore::open(root, config(2048)).unwrap();
    let names: Vec<_> = (0..40).map(|i| store.put(&content(i)).unwrap()).collect();
    for name in &names {
        store.pin(*name);
    }
    // The oldest segment loses its run and its first record.
    let oldest = segment_files(root, "seg").remove(0);
    let stem = oldest.file_stem().unwrap().to_str().unwrap().to_owned();
    let run = segment_files(root, "idx")
        .into_iter()
        .find(|p| p.file_name().unwrap().to_str().unwrap().starts_with(&stem))
        .unwrap();
    fs::remove_file(run).unwrap();
    let mut bytes = fs::read(&oldest).unwrap();
    bytes[16 + 40] ^= 1;
    fs::write(&oldest, &bytes).unwrap();

    store.collect(0).unwrap();
    let missing: Vec<_> = (0..names.len()).filter(|&i| store.get(names[i]).unwrap().is_none()).collect();
    assert_eq!(missing, [0], "only the damaged object may be gone");
}

#[test]
#[cfg_attr(debug_assertions, ignore = "measures release builds: cargo test --release")]
fn throughput() {
    fn measure(label: &str, objects: usize, bytes: usize, seconds: f64) -> (f64, f64) {
        let per_second = objects as f64 / seconds;
        let mb_per_second = bytes as f64 / seconds / 1e6;
        println!("{label}: {per_second:.0} objects/s, {mb_per_second:.0} MB/s");
        (per_second, mb_per_second)
    }

    for (size, count, floor_objects, floor_mb) in
        [(64, 200_000, 50_000.0, 3.0), (4096, 20_000, 10_000.0, 50.0)]
    {
        let dir = TempDir::new();
        let store = SegmentStore::open(dir.path(), Config::default()).unwrap();
        let objects: Vec<Vec<u8>> = (0..count)
            .map(|i| {
                let mut bytes = vec![0; size];
                Rng::new(i as u64).fill(&mut bytes);
                bytes
            })
            .collect();
        let total = size * count;

        let started = Instant::now();
        let names: Vec<_> = objects.iter().map(|bytes| store.put(bytes).unwrap()).collect();
        store.sync().unwrap();
        let (put, put_mb) = measure(&format!("put {size} B"), count, total, started.elapsed().as_secs_f64());

        let started = Instant::now();
        for name in &names {
            assert!(store.get(*name).unwrap().is_some());
        }
        let (get, get_mb) = measure(&format!("get {size} B"), count, total, started.elapsed().as_secs_f64());

        drop(store);
        let started = Instant::now();
        let store = SegmentStore::open(dir.path(), Config::default()).unwrap();
        measure(
            &format!("open with {count} objects of {size} B"),
            count,
            total,
            started.elapsed().as_secs_f64(),
        );
        assert_eq!(store.stats().objects, count as u64);

        assert!(put >= floor_objects && put_mb >= floor_mb, "put is too slow");
        assert!(get >= floor_objects && get_mb >= floor_mb, "get is too slow");
    }
}
