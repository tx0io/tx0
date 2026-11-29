//! Kills at every step. A random history of operations runs once to count its file
//! operations, then once for each of them, stopped there as if the process had been killed.
//! After a kill the store is reopened, sometimes with a second kill during recovery, and must
//! hold every object it had written out and kept, and nothing that is wrong.

#![allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]

use std::collections::{BTreeMap, BTreeSet};

use tx0_testkit::{Rng, TempDir, cases, cases_heavy, for_each_seed};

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
    // Stored but possibly still in the buffer, which a kill loses.
    let mut buffered = BTreeSet::new();
    let pick = |names: &[Fingerprint], i: usize| (!names.is_empty()).then(|| names[i % names.len()]);
    for op in ops {
        match op {
            Op::Put(bytes) => {
                let name = SegmentStore::name_of(bytes);
                names.push(name);
                expected.known.insert(name, bytes.clone());
                if store.put(bytes).is_err() {
                    break;
                }
                buffered.insert(name);
            }
            &Op::Get(i) => {
                if let Some(name) = pick(&names, i) {
                    let got = store.get(name).unwrap();
                    if expected.must.contains(&name) || buffered.contains(&name) {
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
                buffered.clear();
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
                expected.must.append(&mut buffered);
            }
            Op::Reopen => {
                // What dropping does, but with the error seen.
                if store.sync().is_err() {
                    break;
                }
                expected.must.append(&mut buffered);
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

/// Checks the catalog against the files: every segment it knows exists, runs list disjoint
/// segments, and every location holds its object.
fn check(store: &SegmentStore) {
    let view = &store.view;
    let listing = catalog::list(&view.dir).unwrap();
    let locations: Vec<(Fingerprint, Location)> = {
        let catalog = read(&view.catalog);
        for id in catalog.sealed.keys().chain(catalog.active.keys()) {
            assert!(listing.segments.contains(id), "segment {id} is gone");
        }
        for id in catalog.sealed.keys() {
            assert!(!catalog.active.contains_key(id), "segment {id} is sealed and unsealed");
        }
        let mut listed = BTreeSet::new();
        for run in &catalog.runs {
            for id in run.run.ids() {
                assert!(listed.insert(id), "segment {id} is in two runs");
            }
        }
        let mut locations: Vec<(Fingerprint, Location)> = catalog
            .runs
            .iter()
            .flat_map(|r| r.run.iter())
            .filter(|l| catalog.sealed.contains_key(&l.segment))
            .map(|l| (l.name, Location::from(l)))
            .collect();
        locations.extend(catalog.active.values().flat_map(|a| a.entries.iter().map(|(n, l)| (*n, *l))));
        locations
    };
    for (name, location) in locations {
        let mut buf = Vec::new();
        let payload = match store.read_buffered(location, name, &mut buf) {
            Some(payload) => payload,
            None => view.read_into(location, name, &mut buf).unwrap(),
        };
        assert!(matches!(payload, Record::Valid(_)), "{name} at {location:?} is not readable");
    }
}

/// After a collection, the store fits the budget, or everything outside the unsealed segments
/// is pinned.
fn check_budget(store: &SegmentStore, budget: u64) {
    let catalog = read(&store.view.catalog);
    if catalog.bytes() > budget {
        let pins = lock(&store.pins);
        for run in &catalog.runs {
            for listed in run.run.iter().filter(|l| catalog.sealed.contains_key(&l.segment)) {
                assert!(pins.contains(&listed.name), "unpinned object kept over budget");
            }
        }
    }
}

fn verify_after_kill(root: &Path, expected: &Expected, rng: &mut Rng) {
    if rng.chance(1, 3) {
        // Kill the recovery itself somewhere in its first steps: taking over the segment of
        // the killed process, or sealing it.
        kill::after(Some(rng.below(12)));
        if let Ok(store) = SegmentStore::open(root, CONFIG) {
            let _ = store.put(b"during recovery");
        }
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
    let extra = u64::from(store.contains(SegmentStore::name_of(b"during recovery")));
    assert_eq!(store.stats().objects, present + extra);
    let name = store.put(b"after the crash").unwrap();
    drop(store);
    let store = SegmentStore::open(root, CONFIG).unwrap();
    assert!(store.contains(name));
    check(&store);
    store.verify().unwrap();
    check(&store);
    for name in &expected.must {
        assert!(store.contains(*name), "lost {name} in maintenance");
    }
}

/// Runs the history of `seed` once for each step, killed there.
fn kill_at_every_step(seed: u64) {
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
}

#[test]
fn a_kill_at_any_step_loses_nothing_kept_and_returns_nothing_wrong() {
    for_each_seed(cases_heavy(25), kill_at_every_step);
}

/// A collection whose second round copied pinned objects into the segment that held the
/// first round's copies, until it was sealed: the unpinned copies in it stayed, over budget.
#[test]
fn a_collection_leaves_no_unpinned_copy_of_its_own_over_budget() {
    kill_at_every_step(56);
}

#[test]
fn runs_round_trip_and_reject_damage() {
    for_each_seed(cases(200), |seed| {
        let mut rng = Rng::new(seed);
        let ids: BTreeSet<u64> = (0..=rng.below(4)).map(|_| 1 + rng.below(1 << 40)).collect();
        let rows: Vec<run::Row> =
            ids.iter().map(|&id| run::Row { id, len: rng.below(1 << 20), records: 0 }).collect();
        let mut entries: Vec<Listed> = (0..rng.below(300))
            .map(|i| {
                let mut name = [0; 32];
                rng.fill(&mut name);
                Listed {
                    name: Fingerprint::from_bytes(name),
                    segment: rng.pick(&rows).id,
                    ordinal: u32::try_from(i).unwrap(),
                    offset: rng.below(1 << 31),
                    len: rng.below(1 << 20),
                }
            })
            .collect();
        let bytes = run::encode(&rows, &mut entries);
        let opened = Run::from_bytes(bytes.clone()).unwrap();
        assert!(opened.verify());
        assert_eq!(opened.rows, rows);
        assert_eq!(opened.iter().collect::<Vec<_>>(), entries);
        for entry in &entries {
            assert!(opened.find(&entry.name).any(|found| found == *entry));
        }
        assert!(Run::from_bytes(bytes[..rng.index(bytes.len())].to_vec()).is_none());
        let mut flipped = bytes;
        let at = rng.index(flipped.len());
        flipped[at] ^= 1 << rng.below(8);
        assert!(Run::from_bytes(flipped).is_none_or(|run| !run.verify()));
    });
}

#[test]
fn sidecars_give_only_whole_entries() {
    let names: Vec<Fingerprint> = (0..3u8).map(|i| Fingerprint::from_bytes([i; 32])).collect();
    let mut bytes = Vec::new();
    for (i, name) in names.iter().enumerate() {
        format::encode_sidecar(&mut bytes, *name, i as u64 * 10);
    }
    for cut in 0..=bytes.len() {
        let decoded: Vec<_> = format::decode_sidecar(&bytes[..cut]).collect();
        assert_eq!(decoded.len(), cut / format::SIDECAR_ENTRY);
        for (i, (name, len)) in decoded.into_iter().enumerate() {
            assert_eq!((name, len), (names[i], i as u64 * 10));
        }
    }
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
        let name = SegmentStore::name_of(&payload);
        let mut record = Vec::new();
        format::encode_record(&mut record, name, &payload);
        let range = format::record_payload(&record, name).unwrap();
        assert_eq!(&record[range], &payload[..]);
        assert_eq!(format::record_payload(&record, SegmentStore::name_of(b"other")), None);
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

/// Resident memory of this process in KiB, on Linux.
fn resident_kib() -> u64 {
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    status
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|v| v.trim().trim_end_matches(" kB").parse().ok())
        .unwrap_or(0)
}

/// Opening costs the same at any size. Builds a store of `TX0_SCALE_MB` megabytes (default
/// 20480) of records of `TX0_SCALE_RECORD` bytes (default 4096): segments are sparse files, so
/// only the runs take space, laid out as merging leaves them.
#[test]
#[ignore = "builds a large store: TX0_SCALE_MB=20480 cargo test --release -p tx0-store -- --ignored scale --nocapture"]
fn scale_open_cost_does_not_grow_with_the_store() {
    let var =
        |name: &str, default: u64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default);
    let (megabytes, record) = (var("TX0_SCALE_MB", 20 << 10), var("TX0_SCALE_RECORD", 4096));
    let segment_size: u64 = 64 << 20;
    let segments = ((megabytes << 20) / segment_size).max(1);
    let per_segment = (segment_size - SEGMENT_HEADER) / (record + RECORD_OVERHEAD);
    let dir = TempDir::new();
    let segments_dir = dir.path().join("segments");
    fs::create_dir_all(&segments_dir).unwrap();
    let started = std::time::Instant::now();
    let mut id = 1u64;
    let mut left = segments;
    let mut sample = Vec::new();
    // Runs of 2^k segments, largest first, as a binary counter of merges leaves them.
    while left > 0 {
        let size = 1u64 << left.ilog2();
        let ids: Vec<u64> = (id..id + size).collect();
        let rows: Vec<run::Row> = ids
            .iter()
            .map(|&id| run::Row { id, len: segment_size, records: u32::try_from(per_segment).unwrap() })
            .collect();
        let mut entries: Vec<Listed> = Vec::with_capacity((size * per_segment) as usize);
        for &segment in &ids {
            let file = File::create(catalog::segment_path(&segments_dir, segment, SEGMENT)).unwrap();
            std::io::Write::write_all(&mut &file, &format::segment_header(segment)).unwrap();
            file.set_len(segment_size).unwrap();
            for ordinal in 0..per_segment {
                let name = Fingerprint::of("scale", &(segment, ordinal));
                entries.push(Listed {
                    name,
                    segment,
                    ordinal: u32::try_from(ordinal).unwrap(),
                    offset: SEGMENT_HEADER + ordinal * (record + RECORD_OVERHEAD),
                    len: record,
                });
            }
        }
        sample.extend(entries.iter().step_by(997).map(|e| e.name));
        entries.sort_unstable_by(run::order);
        let path = catalog::run_path(&segments_dir, id, id + size - 1);
        let out = std::io::BufWriter::new(File::create(&path).unwrap());
        let mut writer = RunWriter::new(out, rows, entries.len() as u64).unwrap();
        for entry in &entries {
            writer.push(entry).unwrap();
        }
        writer.finish().unwrap();
        id += size;
        left -= size;
    }
    let run_bytes: u64 = catalog::list(&segments_dir)
        .unwrap()
        .runs
        .iter()
        .map(|name| fs::metadata(segments_dir.join(name)).unwrap().len())
        .sum();
    println!(
        "built {segments} segments, {} records, {} MB of runs in {:.1} s",
        segments * per_segment,
        run_bytes >> 20,
        started.elapsed().as_secs_f64()
    );
    for round in 0..3 {
        let before = resident_kib();
        let started = std::time::Instant::now();
        let store = SegmentStore::open(dir.path(), Config::default()).unwrap();
        let open = started.elapsed();
        let after = resident_kib();
        let started = std::time::Instant::now();
        for name in &sample {
            assert!(store.contains(*name));
        }
        let lookups = started.elapsed();
        println!(
            "round {round}: open {:.2} ms, resident +{} KiB; {} lookups {:.1} µs each, resident +{} KiB",
            open.as_secs_f64() * 1e3,
            after.saturating_sub(before),
            sample.len(),
            lookups.as_secs_f64() * 1e6 / sample.len() as f64,
            resident_kib().saturating_sub(after),
        );
        assert_eq!(store.stats().segments, segments);
    }
}

/// A handle that ends with many records in its segment seals it, so the next handle reads no
/// sidecar; one that ends with a few leaves the segment for the next writer to fill.
#[test]
fn a_large_segment_is_sealed_when_its_handle_ends() {
    let dir = TempDir::new();
    let sidecars = || {
        fs::read_dir(dir.path().join("segments"))
            .unwrap()
            .filter(|e| e.as_ref().unwrap().path().extension().is_some_and(|x| x == SIDECAR))
            .count()
    };
    let store = SegmentStore::open(dir.path(), Config::default()).unwrap();
    let few: Vec<Fingerprint> = (0..10u32).map(|i| store.put(&i.to_le_bytes()).unwrap()).collect();
    drop(store);
    assert_eq!(sidecars(), 1);
    let store = SegmentStore::open(dir.path(), Config::default()).unwrap();
    let many: Vec<Fingerprint> =
        (10..10 + SEAL_ON_CLOSE as u32).map(|i| store.put(&i.to_le_bytes()).unwrap()).collect();
    drop(store);
    assert_eq!(sidecars(), 0);
    let store = SegmentStore::open(dir.path(), Config::default()).unwrap();
    for name in few.iter().chain(&many) {
        assert_eq!(store.get(*name).unwrap().map(|b| SegmentStore::name_of(&b)), Some(*name));
    }
}

/// A reader that finds a pinned object's segment collected looks again, and keeps looking
/// for as long as each copy it finds is collected before it reads it. Here the copy is moved
/// twice while one read is under way: each time the reader is about to read a copy, the
/// writer collects the segment that holds it.
#[test]
fn a_pinned_object_moved_twice_during_one_read_is_still_found() {
    const SIZE: u64 = 2048;
    let dir = TempDir::new();
    let store = SegmentStore::open(dir.path(), Config { segment_size: SIZE, budget: u64::MAX }).unwrap();
    let pinned = store.put(b"the pinned object").unwrap();
    assert!(store.pin(pinned));
    let filler = std::cell::Cell::new(0u64);
    // Fills the writer's segment until it is sealed, so that the pinned copy in it can be
    // collected.
    let seal = || {
        let sealed = read(&store.view.catalog).sealed.len();
        while read(&store.view.catalog).sealed.len() == sealed {
            filler.set(filler.get() + 1);
            store.put(&[filler.get().to_le_bytes().as_slice(), &[0; 100]].concat()).unwrap();
        }
    };
    seal();
    let moves = std::cell::Cell::new(0);
    let found = store
        .view
        .get_with(pinned, <[u8]>::to_vec, |location, _| {
            if moves.get() < 2 && read(&store.view.catalog).sealed.contains_key(&location.segment) {
                moves.set(moves.get() + 1);
                store.collect(0).unwrap();
                assert!(!read(&store.view.catalog).sealed.contains_key(&location.segment));
                seal();
            }
            None
        })
        .unwrap();
    assert_eq!(moves.get(), 2);
    assert_eq!(found.as_deref(), Some(b"the pinned object".as_slice()));
}
