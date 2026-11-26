//! Properties of whole artifacts, on a model kind that uses every kind of section and
//! nests itself.

use tx0_fingerprint::Fingerprint;
use tx0_format::{Error, Sections, SectionsWriter, TableWriter, open};
use tx0_testkit::{Gen, check};

const KIND: [u8; 4] = *b"TEST";
const VERSION: u32 = 3;
const ROW_SIZE: usize = 24;
/// Deeper than the generator goes, so only damaged input reaches it.
const MAX_DEPTH: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Doc {
    blob: Vec<u8>,
    name: String,
    small: Vec<u32>,
    large: Vec<u64>,
    words: Vec<String>,
    rows: Vec<Row>,
    children: Vec<Doc>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Row {
    tag: u8,
    count: u32,
    size: u64,
    delta: i64,
    code: [u8; 3],
}

fn write(doc: &Doc) -> SectionsWriter {
    let mut sections = SectionsWriter::new();
    sections.bytes(&doc.blob);
    sections.str(&doc.name);
    sections.u32s(doc.small.iter().copied());
    sections.u64s(doc.large.iter().copied());
    sections.strings(doc.words.iter().map(String::as_str));
    let mut rows = TableWriter::new(ROW_SIZE);
    for row in &doc.rows {
        rows.push(|r| {
            r.u8(0, row.tag);
            r.u32(1, row.count);
            r.u64(5, row.size);
            r.i64(13, row.delta);
            r.bytes(21, &row.code);
        });
    }
    sections.table(&rows);
    let mut children = SectionsWriter::new();
    for child in &doc.children {
        children.sections(&write(child));
    }
    sections.sections(&children);
    sections
}

fn encode(doc: &Doc) -> Vec<u8> {
    write(doc).finish(KIND, VERSION)
}

fn decode(bytes: &[u8]) -> Result<Doc, Error> {
    read(open(bytes, KIND, VERSION)?, 0)
}

fn read(sections: Sections<'_>, depth: usize) -> Result<Doc, Error> {
    if depth > MAX_DEPTH {
        return Err(Error::Malformed("nested too deeply"));
    }
    let [blob, name, small, large, words, rows, children] = sections.exactly()?;
    Ok(Doc {
        blob: blob.bytes().to_vec(),
        name: name.str()?.to_owned(),
        small: small.u32s()?.iter().collect(),
        large: large.u64s()?.iter().collect(),
        words: words.strings()?.iter().map(str::to_owned).collect(),
        rows: rows
            .table(ROW_SIZE)?
            .iter()
            .map(|r| Row {
                tag: r.u8(0),
                count: r.u32(1),
                size: r.u64(5),
                delta: r.i64(13),
                code: *r.bytes(21),
            })
            .collect(),
        children: children
            .sections()?
            .iter()
            .map(|child| read(child.sections()?, depth + 1))
            .collect::<Result<_, _>>()?,
    })
}

fn doc(g: &mut Gen) -> Doc {
    Doc {
        blob: g.bytes(0..=40),
        name: g.string(0..=12),
        small: g.vec(0..=10, Gen::int),
        large: g.vec(0..=10, Gen::int),
        words: g.vec(0..=6, |g| g.string(0..=8)),
        rows: g.vec(0..=5, |g| Row {
            tag: g.int(),
            count: g.int(),
            size: g.int(),
            delta: g.int(),
            code: [g.int(), g.int(), g.int()],
        }),
        children: if g.branch() { g.nested(|g| g.vec(1..=3, doc)) } else { Vec::new() },
    }
}

/// Sets the length and checksum to match the bytes, so that damage passes the checksum
/// and reaches the structural checks.
fn reseal(bytes: &mut [u8]) {
    let Some(body_len) = bytes.len().checked_sub(32).filter(|&n| n >= 16) else { return };
    let length = u32::try_from(bytes.len()).unwrap();
    bytes[12..16].copy_from_slice(&length.to_le_bytes());
    let checksum = Fingerprint::of_bytes("tx0 artifact checksum v1", &bytes[..body_len]);
    bytes[body_len..].copy_from_slice(checksum.as_bytes());
}

/// Changes `bytes` in one of the ways storage and transfer damage data, or in ways that
/// target lengths and offsets.
fn damage(g: &mut Gen, bytes: &mut Vec<u8>) {
    const INTERESTING: [u32; 10] = [0, 1, 2, 3, 4, 7, 8, 255, 0x8000_0000, u32::MAX];
    match g.below(6) {
        0 => {
            let i = g.index(bytes.len());
            bytes[i] ^= 1 << g.below(8);
        }
        1 => bytes.truncate(g.index(bytes.len())),
        2 => {
            let i = g.index(bytes.len() + 1);
            bytes.insert(i, g.int());
        }
        3 => {
            let i = g.index(bytes.len());
            let n = 1 + g.index(bytes.len() - i);
            bytes.drain(i..i + n);
        }
        4 => {
            let i = g.index(bytes.len());
            bytes[i] = g.int();
        }
        _ if bytes.len() >= 4 => {
            let i = g.index(bytes.len() / 4) * 4;
            let value = if g.bool() { *g.pick(&INTERESTING) } else { g.int() };
            bytes[i..i + 4].copy_from_slice(&value.to_le_bytes());
        }
        _ => bytes.clear(),
    }
}

#[test]
fn documents_round_trip() {
    check("documents_round_trip", 1_000, |g| {
        let doc = g.draw(doc);
        let bytes = encode(&doc);
        assert_eq!(decode(&bytes), Ok(doc));
    });
}

#[test]
fn sections_start_aligned_and_borrow_from_the_input() {
    fn visit(sections: Sections<'_>, base: usize) {
        for section in sections.iter() {
            assert_eq!((section.bytes().as_ptr() as usize - base) % 8, 0);
            if let Ok(nested) = section.sections() {
                visit(nested, base);
            }
        }
    }
    check("sections_aligned", 300, |g| {
        let bytes = encode(&g.draw(doc));
        visit(open(&bytes, KIND, VERSION).unwrap(), bytes.as_ptr() as usize);
    });
}

#[test]
fn damaged_artifacts_are_rejected() {
    check("damaged_rejected", 2_000, |g| {
        let original = encode(&g.draw(doc));
        let mut bytes = original.clone();
        for _ in 0..=g.below(3) {
            if !bytes.is_empty() {
                damage(g, &mut bytes);
            }
        }
        g.assume(bytes != original);
        assert!(decode(&bytes).is_err());
    });
}

/// With the checksum repaired, damage reaches every structural check. Reading must never
/// panic, and whatever it accepts must be the one encoding of what it read.
#[test]
fn resealed_damage_is_rejected_or_canonical() {
    check("resealed_damage", 5_000, |g| {
        let mut bytes = encode(&g.draw(doc));
        for _ in 0..=g.below(3) {
            if bytes.len() > 48 {
                damage(g, &mut bytes);
            }
        }
        reseal(&mut bytes);
        if let Ok(doc) = decode(&bytes) {
            assert_eq!(encode(&doc), bytes);
        }
    });
}

#[test]
fn random_bytes_are_rejected_or_canonical() {
    check("random_bytes", 5_000, |g| {
        let mut bytes = g.bytes(0..=200);
        if g.bool() && bytes.len() >= 48 {
            bytes[..4].copy_from_slice(b"TX0A");
            bytes[4..8].copy_from_slice(&KIND);
            bytes[8..12].copy_from_slice(&VERSION.to_le_bytes());
            reseal(&mut bytes);
        }
        if let Ok(doc) = decode(&bytes) {
            assert_eq!(encode(&doc), bytes);
        }
    });
}

/// Well-formed lists of sections of the wrong shape: random trees of sections decoded as
/// documents.
#[test]
fn foreign_section_trees_are_rejected_or_canonical() {
    fn tree(g: &mut Gen) -> SectionsWriter {
        let mut sections = SectionsWriter::new();
        for _ in 0..g.below(9) {
            match g.below(5) {
                0 => sections.bytes(&g.bytes(0..=12)),
                1 => sections.u32s(g.vec(0..=3, Gen::int)),
                2 => sections.strings(g.vec(0..=3, |g| g.string(0..=3)).iter().map(String::as_str)),
                3 if g.branch() => sections.sections(&g.nested(tree)),
                _ => sections.sections(&SectionsWriter::new()),
            }
        }
        sections
    }
    check("foreign_trees", 3_000, |g| {
        let bytes = tree(g).finish(KIND, VERSION);
        if let Ok(doc) = decode(&bytes) {
            assert_eq!(encode(&doc), bytes);
        }
    });
}
