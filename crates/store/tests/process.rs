//! A real writer process, killed at a random point. This lives in its own test binary:
//! while a child process starts, it holds copies of the parent's file descriptors, and with
//! them the write locks of stores that tests on other threads are opening.

use std::env;
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};

use tx0_store::{Config, SegmentStore, Store};
use tx0_testkit::{Rng, TempDir, cases, for_each_seed};

fn config() -> Config {
    Config { segment_size: 4096, budget: u64::MAX }
}

fn content(i: usize) -> Vec<u8> {
    let mut rng = Rng::new(i as u64);
    let mut bytes = vec![0; rng.index(601)];
    rng.fill(&mut bytes);
    bytes
}

/// Names the store a child process of `a_killed_writer_loses_nothing_it_synced_and_pinned`
/// writes to.
const CHILD_STORE: &str = "TX0_STORE_CHILD";

struct KillOnDrop(Child);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "runs as the child process of a_killed_writer_loses_nothing_it_synced_and_pinned"]
fn writer_child() {
    let Ok(root) = env::var(CHILD_STORE) else { return };
    let store = SegmentStore::open(Path::new(&root), config()).unwrap();
    let mut out = std::io::stdout();
    writeln!(out, "open").unwrap();
    for i in 0..100_000 {
        let name = store.put(&content(i)).unwrap();
        if i.is_multiple_of(10) {
            store.pin(name);
        }
        if i % 50 == 49 {
            store.sync().unwrap();
            writeln!(out, "synced {}", i + 1).unwrap();
        }
        if i % 300 == 299 {
            store.collect(store.stats().bytes / 2).unwrap();
        }
    }
}

#[test]
fn a_killed_writer_loses_nothing_it_synced_and_pinned() {
    for_each_seed(cases(4), |seed| {
        let mut rng = Rng::new(seed);
        let dir = TempDir::new();
        let mut child = KillOnDrop(
            Command::new(env::current_exe().unwrap())
                .args(["writer_child", "--exact", "--ignored", "--nocapture", "--test-threads=1"])
                .env(CHILD_STORE, dir.path())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        );
        let mut lines = BufReader::new(child.0.stdout.take().unwrap()).lines().map(Result::unwrap);
        // The test harness may have started the line.
        assert!(lines.any(|line| line.ends_with("open")));
        let error = SegmentStore::open(dir.path(), config()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::WouldBlock, "the child holds the lock");

        let target = 50 * (1 + rng.index(30));
        let synced = lines
            .find_map(|line| {
                line.strip_prefix("synced ").and_then(|n| n.parse().ok()).filter(|&n| n >= target)
            })
            .unwrap();
        drop(child);

        let store = SegmentStore::open(dir.path(), config()).unwrap();
        for i in 0..synced + 1000 {
            match store.get(Store::name_of(&content(i))).unwrap() {
                Some(bytes) => assert_eq!(bytes, content(i)),
                None => assert!(i >= synced || !i.is_multiple_of(10), "lost object {i}"),
            }
        }
    });
}
