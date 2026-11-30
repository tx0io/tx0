//! Reports kept for reuse: when nothing a check depends on has changed, its report is
//! written again as it was, without looking up and decoding the analysis of every file.
//!
//! A report is keyed by everything it depends on: the tool, the root, `tx0.toml`, the
//! options, the date (suppressions expire), the scope, and the path and content of every
//! file checked. It is reused only while the last-run record is still the one the report
//! left, so the record stays what a check would have written. Checks that compare with git
//! or with the previous run are not kept, because their answer depends on more than this.

use std::fs;
use std::io::{Read, Write as _};
use std::path::{Path, PathBuf};

use tx0_fingerprint::{Fingerprint, StableHasher};
use tx0_index::Entry;

use crate::State;
use crate::check::{BASELINE_FILE, CONFIG_FILE, Tree};
use crate::report::{Format, Options};

const HEADER: &str = "tx0 report v3 ";

/// Reports kept per root; the oldest are removed.
const KEPT: usize = 4;

/// Reports up to this size are kept as they are; larger ones compressed.
const RAW_SIZE: usize = 64 << 20;

/// Reports larger than this are never kept, whatever the cache's budget.
const MAX_SIZE: u64 = 1 << 30;

/// The largest report kept for a cache of `budget` bytes: a quarter of the budget, and no
/// more than [`MAX_SIZE`]. A large tree's report is what makes its unchanged checks fast, so
/// it is kept as long as the cache can hold it beside the analyses it stands for.
pub(crate) fn limit(budget: u64) -> usize {
    usize::try_from((budget / 4).min(MAX_SIZE)).unwrap_or(usize::MAX)
}

/// A report as it was written, with the verdict of the gate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Stored {
    pub(crate) output: Vec<u8>,
    /// The failed conditions of the gate; `None` when it passed.
    pub(crate) failed: Option<Vec<String>>,
    /// The notes the check wrote on standard error besides the report, such as files it
    /// skipped, which every run that takes the report writes again.
    pub(crate) notes: Vec<String>,
}

/// The key of a check, or `None` when its report is not kept.
pub(crate) fn key(
    tree: &Tree<'_>,
    files: &[Entry],
    scope: &[String],
    options: &Options,
) -> Option<Fingerprint> {
    if options.since.is_some() || options.delta {
        return None;
    }
    let mut hasher = StableHasher::new("tx0 report key v1");
    // The build, not only the version: a build with other rules under the same version
    // must not take the report of another.
    hasher.write(crate::BUILD);
    hasher.write(&tree.root.to_string_lossy().into_owned());
    hasher.write(&fs::read(tree.root.join(CONFIG_FILE)).ok());
    let format = match options.format {
        Format::Human => 0u8,
        Format::Agent => 1,
        Format::Json => 2,
        Format::Sarif => 3,
    };
    hasher.write(&format);
    hasher.write(&options.level.map(tx0_diagnostics::Severity::as_str));
    hasher.write(&options.choice.tier.map(tx0_config::Tier::as_str));
    hasher.write(&options.choice.profile);
    hasher.write(&options.choice.uses);
    hasher.write(&options.max);
    hasher.write(&options.new);
    if options.new {
        let path = options.baseline.as_ref().map_or_else(
            || tree.root.join(tree.config.baseline.as_deref().unwrap_or(BASELINE_FILE)),
            PathBuf::from,
        );
        hasher.write(&path.to_string_lossy().into_owned());
        hasher.write(&fs::read(&path).ok());
    }
    let today = tree.context.today;
    hasher.write(&(today.year, today.month, today.day));
    hasher.write(scope);
    hasher.write(&files.len());
    // Hashed as one run of bytes: each path with its length, then its content's fingerprint.
    let mut bytes = Vec::with_capacity(files.len() * 80);
    for entry in files {
        bytes.extend_from_slice(&(entry.path.len() as u64).to_le_bytes());
        bytes.extend_from_slice(entry.path.as_bytes());
        bytes.extend_from_slice(entry.content.as_bytes());
    }
    hasher.write_raw(&bytes);
    Some(hasher.finish())
}

fn file(state: &State, key: Fingerprint) -> PathBuf {
    reports(state).join(&key.to_hex()[..16])
}

fn reports(state: &State) -> PathBuf {
    state.last.with_file_name("reports")
}

/// The report kept under `key`, if the last-run record is still the one it left.
pub(crate) fn load(state: &State, key: Fingerprint) -> Option<Stored> {
    let bytes = fs::read(file(state, key)).ok()?;
    let (head, rest) = split_line(&bytes)?;
    let head = std::str::from_utf8(head).ok()?.strip_prefix(HEADER)?;
    let (stored_key, record) = head.split_once(' ')?;
    if stored_key != key.to_hex() || record != main_record_header(state)? {
        return None;
    }
    let (verdict, output) = split_line(rest)?;
    let failed = match std::str::from_utf8(verdict).ok()? {
        "passed" => None,
        verdict => {
            let value = tx0_json::parse(verdict.strip_prefix("failed ")?).ok()?;
            Some(value.as_array()?.iter().map(|v| v.as_str().map(str::to_owned)).collect::<Option<_>>()?)
        }
    };
    let (notes, output) = split_line(output)?;
    let notes = tx0_json::parse(std::str::from_utf8(notes).ok()?).ok()?;
    let notes = notes.as_array()?.iter().map(|v| v.as_str().map(str::to_owned)).collect::<Option<_>>()?;
    let output = match output.split_first()? {
        (b'R', raw) => raw.to_vec(),
        (b'Z', packed) => crate::lz::decompress(packed)?,
        (b'B', packed) => crate::lz::decompress_blocks(packed)?,
        _ => return None,
    };
    Some(Stored { output, failed, notes })
}

/// A report as it is kept, or `None` when that is larger than `limit` bytes. It depends on
/// the report alone, so it can be made while the last-run record is still being written.
pub(crate) fn pack(output: &[u8], limit: usize) -> Option<Vec<u8>> {
    // Findings repeat their rules, paths and messages: a large report is kept compressed,
    // which takes a third of its size or less. A smaller one is kept as it is, so that
    // taking it costs no more than reading it.
    let packed = if output.len() > RAW_SIZE {
        let mut packed = vec![b'B'];
        packed.extend_from_slice(&crate::lz::compress_blocks(output));
        packed
    } else {
        let mut raw = Vec::with_capacity(output.len() + 1);
        raw.push(b'R');
        raw.extend_from_slice(output);
        raw
    };
    (packed.len() <= limit).then_some(packed)
}

/// [`pack`] for a report written in pieces that follow each other, and then `tail`: each
/// piece of a large report is compressed as a block of its own, and nothing is copied to
/// put them together.
pub(crate) fn pack_pieces(pieces: &[String], tail: &str, limit: usize) -> Option<Vec<u8>> {
    let len: usize = pieces.iter().map(String::len).sum::<usize>() + tail.len();
    if len > limit {
        return None;
    }
    let packed = if len > RAW_SIZE {
        let blocks: Vec<&[u8]> = pieces
            .iter()
            .map(String::as_bytes)
            .chain((!tail.is_empty()).then_some(tail.as_bytes()))
            .collect();
        let mut packed = vec![b'B'];
        packed.extend_from_slice(&crate::lz::compress_pieces(&blocks));
        packed
    } else {
        let mut raw = Vec::with_capacity(len + 1);
        raw.push(b'R');
        for piece in pieces {
            raw.extend_from_slice(piece.as_bytes());
        }
        raw.extend_from_slice(tail.as_bytes());
        raw
    };
    (packed.len() <= limit).then_some(packed)
}

/// Keeps a report [`pack`] made under `key`, with the verdict of the gate, beside the
/// last-run record as it is now: the record must already be the one this check wrote.
pub(crate) fn save_packed(
    state: &State,
    key: Fingerprint,
    packed: &[u8],
    failed: Option<&[String]>,
    notes: &[String],
) {
    let Some(record) = record_header(state) else { return };
    let dir = reports(state);
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let verdict = match failed {
        None => "passed".to_owned(),
        Some(failed) => {
            let mut w = tx0_json::Writer::new();
            w.begin_array();
            for condition in failed {
                w.string(condition);
            }
            w.end_array();
            format!("failed {}", w.finish())
        }
    };
    let mut w = tx0_json::Writer::new();
    w.begin_array();
    for note in notes {
        w.string(note);
    }
    w.end_array();
    let head = format!("{HEADER}{} {record}\n{verdict}\n{}\n", key.to_hex(), w.finish());
    let _ = crate::atomic::replace_with(&file(state, key), false, |f| {
        f.write_all(head.as_bytes())?;
        f.write_all(packed)
    });
    prune(&dir);
}

/// Removes all but the newest kept reports.
fn prune(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if files.len() <= KEPT {
        return;
    }
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    for (_, path) in files.into_iter().skip(KEPT) {
        let _ = fs::remove_file(path);
    }
}

/// The first line of the last-run record, which names its content, when the record is
/// complete (no checked parts are kept beside it).
fn record_header(state: &State) -> Option<String> {
    if crate::last::part_path(&state.last).exists() {
        return None;
    }
    main_record_header(state)
}

/// The first line of the last-run record itself, whatever checked parts are kept beside it.
///
/// A check of part of the tree, such as a hook, keeps its entries beside the record and
/// leaves the record as it was. A report kept with that record is still the report of the
/// whole tree while its key holds, which covers the content of every file: a check of the
/// whole tree would write that same record and drop the parts, which is what
/// [`drop_parts`] then does.
fn main_record_header(state: &State) -> Option<String> {
    let mut file = fs::File::open(&state.last).ok()?;
    let mut buffer = [0u8; 128];
    let mut filled = 0;
    while filled < buffer.len() {
        match file.read(&mut buffer[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(_) => return None,
        }
    }
    let (line, _) = split_line(&buffer[..filled])?;
    let hash = std::str::from_utf8(line).ok()?.strip_prefix(crate::last::HEADER)?;
    (!hash.is_empty() && !hash.contains(' ')).then(|| hash.to_owned())
}

/// Drops the entries of checked parts kept beside the last-run record, after a report kept
/// with the record was taken: the record is then what a check of the whole tree writes.
pub(crate) fn drop_parts(state: &State) {
    let _ = fs::remove_file(crate::last::part_path(&state.last));
}

fn split_line(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let end = bytes.iter().position(|b| *b == b'\n')?;
    Some((&bytes[..end], &bytes[end + 1..]))
}
