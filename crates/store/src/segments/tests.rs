//! Kills at every step. A random history of operations runs once to count its file
//! operations, then once for each of them, stopped there as if the process had been killed.
//! After a kill the store is reopened, sometimes with a second kill during recovery, and must
//! hold every object it had acknowledged and kept, and nothing that is wrong.

use std::collections::{BTreeMap, BTreeSet};

use tx0_testkit::{Rng, TempDir, cases, for_each_seed};

use super::disk::kill;
use super::*;

#[derive(Clone, Debug)]
enum Op {
    Put(Vec<u8>),
    Get(usize),
    Pin(usize),
    Unpin(usize),
    /// Collect down to this many quarters of the current size.
    Collect(u64),
    Sync,
    Reopen,
}

fn history(rng: &mut Rng) -> Vec<Op> {
    (0..10 + rng.below(30))
        .map(|_| match rng.below(20) {
            0..8 => {
                let max = if rng.chance(1, 10) { 700 } else { 90 };
                let mut bytes = vec![0; rng.index(max)];
                rng.fill(&mut bytes);
                Op::Put(bytes)
            }
            8..11 => Op::Get(rng.index(64)),
            11..13 => Op::Pin(rng.index(64)),
            13 => Op::Unpin(rng.index(64)),
            14..17 => Op::Collect(rng.below(4)),
            17 => Op::Sync,
            _ => Op::Reopen,
        })
        .collect()
}

const CONFIG: Config = Config { segment_size: 300, budget: u64::MAX };

/// What a run leaves for the next opening to check.
#[derive(Default)]
struct Expected {
    /// Every object a put was attempted for.
    known: BTreeMap<Fingerprint, Vec<u8>>,
    /// Objects that must be present.
    must: BTreeSet<Fingerprint>,
}

/// Runs `ops` until the first failure, which under a kill is the kill itself.
fn run(root: &Path, ops: &[Op]) -> Expected {
    let mut expected = Expected::default();
    let Ok(mut store) = SegmentStore::open(root, CONFIG) else { return expected };
    let mut names: Vec<Fingerprint> = Vec::new();
    let mut pinned = BTreeSet::new();
    let pick = |names: &[Fingerprint], i: usize| (!names.is_empty()).then(|| names[i % names.len()]);
    for op in ops {
        match op {
            Op::Put(bytes) => {
                let name = Store::name_of(bytes);
                names.push(name);
                expected.known.insert(name, bytes.clone());
                if store.put(bytes).is_err() {
                    break;
                }
                expected.must.insert(name);
            }
            &Op::Get(i) => {
                if let Some(name) = pick(&names, i) {
                    let got = store.get(name).unwrap();
                    if expected.must.contains(&name) {
                        assert_eq!(got.as_ref(), Some(&expected.known[&name]));
                    }
                }
            }
            &Op::Pin(i) => {
                if let Some(name) = pick(&names, i) {
                    assert_eq!(store.pin(name), store.contains(name));
                    pinned.insert(name);
                }
            }
            &Op::Unpin(i) => {
                if let Some(name) = pick(&names, i) {
                    store.unpin(name);
                    pinned.remove(&name);
                }
            }
            &Op::Collect(quarters) => {
                let budget = store.stats().bytes * quarters / 4;
                expected.must.retain(|name| pinned.contains(name));
                if store.collect(budget).is_err() {
                    break;
                }
                check(&store);
                check_budget(&store, budget);
                expected.must = expected.known.keys().copied().filter(|name| store.contains(*name)).collect();
            }
            Op::Sync => {
                if store.sync().is_err() {
                    break;
                }
            }
            Op::Reopen => {
                drop(store);
                pinned.clear();
                match SegmentStore::open(root, CONFIG) {
                    Ok(reopened) => store = reopened,
                    Err(_) => return expected,
                }
                check(&store);
            }
        }
    }
    expected
}

/// Checks the catalog against the files: the newest segment is the active one, every sealed
/// segment has a matching index file, and every location holds its object.
fn check(store: &SegmentStore) {
    let writer = lock(&store.writer);
    let state = read(&store.shared.state);
    let dir = &store.shared.dir;
    assert_eq!(state.segments.keys().last(), Some(&writer.id));
    assert_eq!(catalog::list(dir, SEGMENT).unwrap(), state.segments.keys().copied().collect::<Vec<_>>());
    for (&id, segment) in &state.segments {
        assert_eq!(segment.reads.is_some(), id != writer.id);
        if id != writer.id {
            let index = format::decode_index(&fs::read(catalog::path(dir, id, INDEX)).unwrap(), id).unwrap();
            assert_eq!(index.len, segment.len);
            assert_eq!(index.records.len(), segment.records as usize);
        }
    }
    for (name, location) in &state.index {
        let file = &state.segments[&location.segment].file;
        assert!(catalog::read_record(file, *location, *name).unwrap().is_some());
    }
}

/// After a collection, the store fits the budget, or everything outside the active segment is
/// pinned.
fn check_budget(store: &SegmentStore, budget: u64) {
    let writer = lock(&store.writer);
    let state = read(&store.shared.state);
    if state.bytes() > budget {
        for (name, location) in &state.index {
            assert!(
                location.segment == writer.id || writer.pins.contains(name),
                "unpinned object kept over budget"
            );
        }
    }
}

fn verify_after_kill(root: &Path, expected: &Expected, rng: &mut Rng) {
    if rng.chance(1, 3) {
        // Kill the recovery itself somewhere in its first steps.
        kill::after(Some(rng.below(12)));
        drop(SegmentStore::open(root, CONFIG));
    }
    kill::after(None);
    let store = SegmentStore::open(root, CONFIG).unwrap();
    check(&store);
    let mut present = 0;
    for (name, bytes) in &expected.known {
        match store.get(*name).unwrap() {
            Some(got) => {
                assert_eq!(&got, bytes, "wrong bytes for {name}");
                present += 1;
            }
            None => assert!(!expected.must.contains(name), "lost {name}"),
        }
    }
    assert_eq!(store.stats().objects, present);
    let name = store.put(b"after the crash").unwrap();
    drop(store);
    let store = SegmentStore::open(root, CONFIG).unwrap();
    assert!(store.contains(name));
    check(&store);
}

#[test]
fn a_kill_at_any_step_loses_nothing_kept_and_returns_nothing_wrong() {
    for_each_seed(cases(25), |seed| {
        let mut rng = Rng::new(seed);
        let ops = history(&mut rng);
        let steps = {
            let dir = TempDir::new();
            kill::after(None);
            run(dir.path(), &ops);
            kill::steps_taken()
        };
        for k in 0..=steps {
            let dir = TempDir::new();
            kill::after(Some(k));
            let expected = run(dir.path(), &ops);
            verify_after_kill(dir.path(), &expected, &mut rng);
        }
    });
}

#[test]
fn index_files_round_trip_and_reject_any_damage() {
    for_each_seed(cases(200), |seed| {
        let mut rng = Rng::new(seed);
        let records: Vec<(Fingerprint, u64)> = (0..rng.below(20))
            .map(|_| {
                let mut name = [0; 32];
                rng.fill(&mut name);
                (Fingerprint::from_bytes(name), rng.below(1000))
            })
            .collect();
        let len = SEGMENT_HEADER + records.iter().map(|(_, len)| len + RECORD_OVERHEAD).sum::<u64>();
        let id = rng.below(1 << 40);
        let bytes = format::encode_index(id, len, &records);
        assert_eq!(
            format::decode_index(&bytes, id),
            Some(format::SegmentIndex { len, records: records.clone() })
        );
        assert_eq!(format::decode_index(&bytes, id + 1), None);
        assert_eq!(format::decode_index(&bytes[..rng.index(bytes.len())], id), None);
        let mut flipped = bytes.clone();
        flipped[rng.index(bytes.len())] ^= 1 << rng.below(8);
        assert_eq!(format::decode_index(&flipped, id), None);
        assert_eq!(format::decode_index(&format::encode_index(id, len + 1, &records), id), None);
    });
}

#[test]
fn marks_files_round_trip_and_reject_any_damage() {
    for_each_seed(cases(200), |seed| {
        let mut rng = Rng::new(seed);
        let marks: Vec<format::Marks> = (0..rng.below(5))
            .map(|segment| {
                let records = u32::try_from(rng.below(300)).unwrap();
                let words = (0..format::word_count(records)).map(|_| rng.next_u64()).collect();
                format::Marks { segment, records, words }
            })
            .collect();
        let bytes = format::encode_marks(&marks);
        assert_eq!(format::decode_marks(&bytes).as_ref(), Some(&marks));
        assert_eq!(format::decode_marks(&bytes[..rng.index(bytes.len())]), None);
        let mut flipped = bytes.clone();
        flipped[rng.index(bytes.len())] ^= 1 << rng.below(8);
        assert_eq!(format::decode_marks(&flipped), None);
    });
}

#[test]
fn records_are_accepted_only_whole_and_under_their_name() {
    for_each_seed(cases(200), |seed| {
        let mut rng = Rng::new(seed);
        let mut payload = vec![0; rng.index(200)];
        rng.fill(&mut payload);
        let name = Store::name_of(&payload);
        let mut record = Vec::new();
        format::encode_record(&mut record, name, &payload);
        let range = format::record_payload(&record, name).unwrap();
        assert_eq!(&record[range], &payload[..]);
        assert_eq!(format::record_payload(&record, Store::name_of(b"other")), None);
        assert_eq!(format::record_payload(&record[..rng.index(record.len())], name), None);
        let mut flipped = record.clone();
        flipped[rng.index(record.len())] ^= 1 << rng.below(8);
        assert_eq!(format::record_payload(&flipped, name), None);
    });
}

#[test]
fn read_sets_mark_each_record_once() {
    let reads = marks::ReadSet::new(130);
    assert!(reads.mark(0) && reads.mark(129) && reads.mark(64));
    assert!(!reads.mark(129));
    assert!(reads.is_marked(64) && !reads.is_marked(65));
    assert!(!reads.mark(130), "out of range");
}
