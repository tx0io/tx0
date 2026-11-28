//! What a daemon keeps hot for the requests it answers: summaries and callers.
//!
//! The daemon maps two tables of its tree's state before it forks a child per request:
//!
//! - `summaries`: stable key of a function to the fingerprint of its latest summary in the
//!   store;
//! - `callers`: stable key of a function to the stable keys of its callers (the reverse call
//!   index), one per line.
//!
//! Over the summaries lies an [`Overlay`] of what requests computed since the table was
//! written. A child sees the maps and the overlay as they were at the fork, without a copy:
//! the pages of the maps belong to the page cache, the overlay's nodes are shared. What the
//! child computes it [`record`]s; before it answers, it writes the records as a [`Delta`]
//! next to the socket. The daemon applies deltas in the order the requests came
//! ([`Deltas`]), so a request sees what every earlier request that has answered computed.
//! A child that dies leaves no delta, or a whole one: it is written to a temporary file and
//! renamed. When the daemon ends, it writes the overlay into the summaries table, so the
//! next daemon starts from it.
//!
//! In a process that answers no daemon request, nothing is mapped and records go nowhere.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tx0_fingerprint::Fingerprint;
use tx0_store::overlay::{TOMBSTONE, key_of};
use tx0_store::{Delta, InOrder, Overlay, Table, TableBuilder};
use tx0_sys::map::Map;

const SUMMARIES: &str = "summaries";
const CALLERS: &str = "callers";
const DELTAS: &str = "deltas";

fn map_table(path: &Path) -> Option<Table<Map>> {
    let file = fs::File::open(path).ok()?;
    Table::open(Map::of(&file).ok()?).ok()
}

/// The mapped tables, shared by every view.
#[derive(Debug, Default)]
struct Maps {
    summaries: Option<Table<Map>>,
    callers: Option<Table<Map>>,
}

/// The mapped tables and the overlay, as one request sees them. Cloning shares both.
#[derive(Clone, Debug, Default)]
pub(crate) struct Hot {
    maps: Arc<Maps>,
    overlay: Overlay,
}

impl Hot {
    /// Maps the tables in the state directory `dir`, where there are any.
    pub(crate) fn open(dir: &Path) -> Self {
        let maps =
            Maps { summaries: map_table(&dir.join(SUMMARIES)), callers: map_table(&dir.join(CALLERS)) };
        Self { maps: Arc::new(maps), overlay: Overlay::new() }
    }

    /// The fingerprint of the latest summary of the function with this stable key.
    #[allow(dead_code)] // Read by the interprocedural pass once it runs in checks.
    pub(crate) fn summary(&self, stable: &str) -> Option<Fingerprint> {
        if let Some(fp) = self.overlay.get(&key_of(stable)) {
            return (fp != TOMBSTONE).then_some(fp);
        }
        let v = self.maps.summaries.as_ref()?.get(stable.as_bytes())?;
        Some(Fingerprint::from_bytes(v.try_into().ok()?))
    }

    /// The callers of the function with this stable key, sorted.
    #[allow(dead_code)] // Read by the interprocedural pass once it runs in checks.
    pub(crate) fn callers(&self, stable: &str) -> Vec<String> {
        let Some(v) = self.maps.callers.as_ref().and_then(|t| t.get(stable.as_bytes())) else {
            return Vec::new();
        };
        String::from_utf8_lossy(v).lines().map(str::to_owned).collect()
    }

    /// Writes the summaries table with the overlay applied, through a temporary file
    /// renamed into place; existing maps keep reading the old one. `names` gives the
    /// stable keys of the overlay's entries.
    fn persist(&self, dir: &Path, names: &HashMap<Fingerprint, String>) -> io::Result<()> {
        if self.overlay.is_empty() {
            return Ok(());
        }
        let mut entries: HashMap<Vec<u8>, Vec<u8>> = HashMap::new();
        if let Some(t) = &self.maps.summaries {
            for (k, v) in t.iter() {
                entries.insert(k.to_vec(), v.to_vec());
            }
        }
        for (key, fp) in self.overlay.entries() {
            let Some(stable) = names.get(&key) else { continue };
            if fp == TOMBSTONE {
                entries.remove(stable.as_bytes());
            } else {
                entries.insert(stable.as_bytes().to_vec(), fp.as_bytes().to_vec());
            }
        }
        let mut builder = TableBuilder::new();
        for (k, v) in entries {
            builder.insert(k, v);
        }
        let temp = dir.join(format!(".{SUMMARIES}.{}.tmp", std::process::id()));
        let written = fs::File::create(&temp).and_then(|mut f| f.write_all(&builder.finish()));
        if let Err(e) = written.and_then(|()| fs::rename(&temp, dir.join(SUMMARIES))) {
            let _ = fs::remove_file(&temp);
            return Err(e);
        }
        Ok(())
    }
}

/// The request this process answers: its view and what it recorded.
#[derive(Debug)]
struct Request {
    view: Hot,
    dir: PathBuf,
    name: String,
    delta: Delta,
}

static REQUEST: Mutex<Option<Request>> = Mutex::new(None);

/// Called in a child right after the fork: the view it answers with and where its delta
/// goes.
pub(crate) fn begin_request(view: Hot, dir: PathBuf, name: String) {
    if let Ok(mut r) = REQUEST.lock() {
        *r = Some(Request { view, dir, name, delta: Delta::default() });
    }
}

/// The view of the request this process answers, if it answers one for a daemon.
#[allow(dead_code)] // Read by the interprocedural pass once it runs in checks.
pub(crate) fn current() -> Option<Hot> {
    REQUEST.lock().ok()?.as_ref().map(|r| r.view.clone())
}

/// Records that the function with this stable key now has the summary with this
/// fingerprint (`None`: the function is gone). Later lookups of this request see it.
/// Nothing happens outside a daemon request.
#[allow(dead_code)] // Called by the interprocedural pass once it runs in checks.
pub(crate) fn record(stable: &str, summary: Option<Fingerprint>) {
    if let Ok(mut r) = REQUEST.lock()
        && let Some(r) = r.as_mut()
    {
        r.delta.entries.push((stable.to_owned(), summary));
        r.view.overlay.insert(key_of(stable), summary.unwrap_or(TOMBSTONE));
    }
}

/// Writes what this request recorded as its delta, possibly nothing. Called before the
/// answer is sent, so a request sent after the answer sees it.
pub(crate) fn finish_request() {
    if let Ok(mut r) = REQUEST.lock()
        && let Some(r) = r.take()
    {
        let _ = r.delta.write(&r.dir, &r.name);
    }
}

/// The daemon's side: the current view, and the requests whose deltas are not applied
/// yet.
#[derive(Debug)]
pub(crate) struct Deltas {
    dir: PathBuf,
    prefix: String,
    order: InOrder<Delta>,
    /// Running children: process id to request number.
    running: HashMap<i32, u64>,
    /// Requests started and not yet released, in order.
    open: Vec<u64>,
    hot: Hot,
    /// Stable keys of the overlay's entries.
    names: HashMap<Fingerprint, String>,
}

impl Deltas {
    /// Maps the tables of the state directory and prepares the directory for deltas.
    pub(crate) fn new(state: &Path) -> Self {
        let dir = state.join(DELTAS);
        // What an earlier daemon left is stale.
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        Self {
            dir,
            prefix: format!("{}-", std::process::id()),
            order: InOrder::new(),
            running: HashMap::new(),
            open: Vec::new(),
            hot: Hot::open(state),
            names: HashMap::new(),
        }
    }

    /// The view a new request gets, after applying every delta that is due.
    pub(crate) fn view(&mut self) -> Hot {
        self.poll();
        self.hot.clone()
    }

    /// Registers a request about to be forked: its number, the directory and name of its
    /// delta.
    pub(crate) fn start(&mut self) -> (u64, PathBuf, String) {
        let n = self.order.start();
        self.open.push(n);
        (n, self.dir.clone(), format!("{}{n}", self.prefix))
    }

    /// Notes the process id of request `n`.
    pub(crate) fn forked(&mut self, n: u64, pid: i32) {
        self.running.insert(pid, n);
    }

    /// The fork of request `n` failed.
    pub(crate) fn not_forked(&mut self, n: u64) {
        self.release(n, None);
    }

    /// Notes children that ended. A request whose child ended without a delta is released
    /// with none, and what a killed child left half-written is removed.
    pub(crate) fn ended(&mut self, pids: &[i32]) {
        for pid in pids {
            if let Some(n) = self.running.remove(pid) {
                let name = format!("{}{n}", self.prefix);
                let _ = fs::remove_file(Delta::temp_path(&self.dir, &name, u32::try_from(*pid).unwrap_or(0)));
                if self.open.contains(&n) {
                    let delta = Delta::take(&self.dir, &name);
                    self.release(n, delta);
                }
            }
        }
    }

    /// Children running.
    pub(crate) fn running(&self) -> usize {
        self.running.len()
    }

    /// Takes the deltas of requests that have answered.
    fn poll(&mut self) {
        for n in self.open.clone() {
            let name = format!("{}{n}", self.prefix);
            if self.dir.join(&name).exists() {
                let delta = Delta::take(&self.dir, &name);
                self.release(n, delta);
            }
        }
    }

    fn release(&mut self, n: u64, delta: Option<Delta>) {
        self.open.retain(|&o| o != n);
        for d in self.order.finish(n, delta) {
            for (stable, _) in &d.entries {
                self.names.entry(key_of(stable)).or_insert_with(|| stable.clone());
            }
            self.hot.overlay.apply(&d);
        }
    }

    /// Writes the overlay into the summaries table and removes the deltas, when the daemon
    /// ends.
    pub(crate) fn persist(&mut self, state: &Path) {
        self.poll();
        let _ = self.hot.persist(state, &self.names);
        let _ = fs::remove_dir_all(&self.dir);
    }

    #[cfg(test)]
    fn hot(&self) -> &Hot {
        &self.hot
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fp(n: u8) -> Fingerprint {
        Fingerprint::from_bytes([n; 32])
    }

    fn write_table(dir: &Path, name: &str, entries: &[(&str, &[u8])]) {
        let mut b = TableBuilder::new();
        for (k, v) in entries {
            b.insert(k.as_bytes(), *v);
        }
        fs::write(dir.join(name), b.finish()).unwrap();
    }

    #[test]
    fn deltas_apply_in_request_order_over_the_mapped_table() {
        let state = tx0_testkit::TempDir::new();
        write_table(state.path(), SUMMARIES, &[("p.A", fp(1).as_bytes()), ("p.B", fp(2).as_bytes())]);
        write_table(state.path(), CALLERS, &[("p.A", b"p.B\np.C")]);
        let mut deltas = Deltas::new(state.path());
        let before = deltas.view();
        assert_eq!(before.summary("p.A"), Some(fp(1)));
        assert_eq!(before.callers("p.A"), ["p.B", "p.C"]);
        assert_eq!(before.summary("p.Z"), None);

        let (a, dir, name_a) = deltas.start();
        let (b, _, name_b) = deltas.start();
        let (c, _, name_c) = deltas.start();
        deltas.forked(a, 101);
        deltas.forked(b, 102);
        deltas.forked(c, 103);
        // The second request answers first: its delta waits for the first.
        Delta { entries: vec![("p.A".into(), Some(fp(9)))] }.write(&dir, &name_b).unwrap();
        assert_eq!(deltas.view().summary("p.A"), Some(fp(1)));
        // The first request was killed while writing: a temporary file, no delta.
        fs::write(Delta::temp_path(&dir, &name_a, 101), b"tx0D").unwrap();
        deltas.ended(&[101]);
        let after_b = deltas.view();
        assert_eq!(after_b.summary("p.A"), Some(fp(9)));
        assert!(!Delta::temp_path(&dir, &name_a, 101).exists());
        // A request that removes a function hides the table's entry.
        Delta { entries: vec![("p.B".into(), None), ("p.N".into(), Some(fp(7)))] }
            .write(&dir, &name_c)
            .unwrap();
        let after_c = deltas.view();
        assert_eq!(after_c.summary("p.B"), None);
        assert_eq!(after_c.summary("p.N"), Some(fp(7)));
        // Views taken earlier are unchanged.
        assert_eq!(before.summary("p.A"), Some(fp(1)));
        assert_eq!(after_b.summary("p.N"), None);
        deltas.ended(&[102, 103]);
        assert_eq!(deltas.running(), 0);

        // At the end, the overlay goes into the table, for the next daemon.
        deltas.persist(state.path());
        assert!(!dir.exists());
        let next = Deltas::new(state.path());
        let hot = next.hot();
        assert_eq!(hot.summary("p.A"), Some(fp(9)));
        assert_eq!(hot.summary("p.B"), None);
        assert_eq!(hot.summary("p.N"), Some(fp(7)));
        assert_eq!(hot.callers("p.A"), ["p.B", "p.C"]);
    }

    #[test]
    fn a_request_records_into_its_view_and_its_delta() {
        let state = tx0_testkit::TempDir::new();
        let mut deltas = Deltas::new(state.path());
        let (n, dir, name) = deltas.start();
        // What a child does after the fork.
        begin_request(deltas.view(), dir.clone(), name.clone());
        record("p.F", Some(fp(3)));
        assert_eq!(current().unwrap().summary("p.F"), Some(fp(3)));
        assert_eq!(deltas.view().summary("p.F"), None);
        finish_request();
        assert!(current().is_none());
        record("p.G", Some(fp(4)));
        deltas.forked(n, 7);
        let view = deltas.view();
        assert_eq!(view.summary("p.F"), Some(fp(3)));
        assert_eq!(view.summary("p.G"), None);
        // The child ends after its delta was taken: nothing more happens.
        deltas.ended(&[7]);
        assert_eq!(deltas.view().summary("p.F"), Some(fp(3)));
    }
}
