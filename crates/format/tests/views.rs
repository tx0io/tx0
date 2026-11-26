//! Header checks and the shape checks of each view, on hand-made input.

use tx0_fingerprint::Fingerprint;
use tx0_format::{Error, Section, SectionsWriter, TableWriter, open};

const KIND: [u8; 4] = *b"VIEW";

fn artifact(build: impl FnOnce(&mut SectionsWriter)) -> Vec<u8> {
    let mut root = SectionsWriter::new();
    build(&mut root);
    root.finish(KIND, 1)
}

/// Reads `content` as the only section of an artifact and passes it to `view`.
fn with_section<T>(content: &[u8], view: impl FnOnce(Section<'_>) -> T) -> T {
    let bytes = artifact(|root| root.bytes(content));
    let [section] = open(&bytes, KIND, 1).unwrap().exactly().unwrap();
    view(section)
}

fn words(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn malformed<T>(result: &Result<T, Error>) -> bool {
    matches!(result, Err(Error::Malformed(_)))
}

#[test]
fn empty_artifact() {
    let bytes = artifact(|_| {});
    assert_eq!(bytes.len(), 16 + 8 + 32);
    assert!(open(&bytes, KIND, 1).unwrap().is_empty());
}

#[test]
fn header_is_checked_in_order() {
    let bytes = artifact(|root| root.str("content"));
    assert_eq!(open(&bytes[..47], KIND, 1).unwrap_err(), Error::Truncated);
    assert_eq!(open(&[0; 64], KIND, 1).unwrap_err(), Error::NotAnArtifact);
    assert_eq!(open(&bytes, *b"OTHR", 1).unwrap_err(), Error::Kind(KIND));
    assert_eq!(open(&bytes[..bytes.len() - 1], KIND, 1).unwrap_err(), Error::Truncated);
    let mut longer = bytes.clone();
    longer.push(0);
    assert_eq!(open(&longer, KIND, 1).unwrap_err(), Error::Malformed("bytes after the checksum"));
    assert_eq!(open(&bytes, KIND, 2).unwrap_err(), Error::Version(1));
    let mut damaged = bytes.clone();
    damaged[30] ^= 0x10;
    assert_eq!(open(&damaged, KIND, 1).unwrap_err(), Error::Checksum);
    let mut damaged = bytes;
    *damaged.last_mut().unwrap() ^= 1;
    assert_eq!(open(&damaged, KIND, 1).unwrap_err(), Error::Checksum);
}

#[test]
fn checksum_covers_the_header() {
    let mut bytes = artifact(|root| root.str("content"));
    bytes[8] = 9;
    let body = bytes.len() - 32;
    assert_eq!(open(&bytes, KIND, 9).unwrap_err(), Error::Checksum);
    let checksum = Fingerprint::of_bytes("tx0 artifact checksum v1", &bytes[..body]);
    bytes[body..].copy_from_slice(checksum.as_bytes());
    assert!(open(&bytes, KIND, 9).is_ok());
}

#[test]
fn integer_arrays() {
    let bytes = artifact(|root| {
        root.u32s([1, u32::MAX]);
        root.u64s([u64::MAX, 0, 7]);
    });
    let [small, large] = open(&bytes, KIND, 1).unwrap().exactly().unwrap();
    let small = small.u32s().unwrap();
    assert_eq!(small.iter().collect::<Vec<_>>(), [1, u32::MAX]);
    assert_eq!((small.get(1), small.get(2)), (Some(u32::MAX), None));
    let large = large.u64s().unwrap();
    assert_eq!(large.iter().rev().collect::<Vec<_>>(), [7, 0, u64::MAX]);
    assert_eq!(large.len(), 3);

    assert!(with_section(&[0; 5], |s| malformed(&s.u32s())));
    assert!(with_section(&[0; 12], |s| malformed(&s.u64s())));
    assert!(with_section(&[0; 12], |s| s.u32s().is_ok()));
}

#[test]
fn strings_pool() {
    let bytes = artifact(|root| root.strings(["", "ä", "", "abc"]));
    let [pool] = open(&bytes, KIND, 1).unwrap().exactly().unwrap();
    let pool = pool.strings().unwrap();
    assert_eq!(pool.iter().collect::<Vec<_>>(), ["", "ä", "", "abc"]);
    assert_eq!((pool.get(3), pool.get(4)), (Some("abc"), None));

    let pool = |count, ends: &[u32], text: &[u8]| [words(&[count]), words(ends), text.to_vec()].concat();
    assert!(with_section(&pool(2, &[2, 3], "äb".as_bytes()), |s| s.strings().is_ok()));
    assert!(with_section(&pool(2, &[1, 3], "äb".as_bytes()), |s| malformed(&s.strings())));
    assert!(with_section(&pool(2, &[2, 1], b"ab"), |s| malformed(&s.strings())));
    assert!(with_section(&pool(1, &[1], b"ab"), |s| malformed(&s.strings())));
    assert!(with_section(&pool(1, &[3], b"ab"), |s| malformed(&s.strings())));
    assert!(with_section(&pool(3, &[1, 2], b"ab"), |s| malformed(&s.strings())));
    assert!(with_section(&pool(1, &[1], &[0xff]), |s| malformed(&s.strings())));
    assert!(with_section(&pool(u32::MAX, &[], b""), |s| malformed(&s.strings())));
    assert!(with_section(&[1, 0], |s| malformed(&s.strings())));
    assert!(with_section(&[0, 0, 0, 0], |s| s.strings().unwrap().is_empty()));
}

#[test]
fn single_string() {
    assert_eq!(with_section("grüße".as_bytes(), |s| s.str().map(str::to_owned)), Ok("grüße".to_owned()));
    assert!(with_section(&[0xc3], |s| malformed(&s.str())));
}

#[test]
fn tables() {
    let mut table = TableWriter::new(13);
    table.push(|r| {
        r.u8(0, 9);
        r.u32(1, 0xdead_beef);
        r.i64(5, -2);
    });
    table.push(|r| r.bytes(10, b"xyz"));
    assert_eq!(table.len(), 2);
    let bytes = artifact(|root| root.table(&table));
    let [section] = open(&bytes, KIND, 1).unwrap().exactly().unwrap();
    let rows = section.table(13).unwrap();
    assert_eq!(rows.len(), 2);
    let first = rows.get(0).unwrap();
    assert_eq!((first.u8(0), first.u32(1), first.i64(5)), (9, 0xdead_beef, -2));
    let second = rows.get(1).unwrap();
    assert_eq!((second.u64(0), second.bytes::<3>(10)), (0, b"xyz"));
    assert!(rows.get(2).is_none());
    assert_eq!(rows.iter().count(), 2);

    assert!(with_section(&[0; 25], |s| malformed(&s.table(13))));
    assert!(with_section(&[0; 26], |s| s.table(13).is_ok()));
    assert!(with_section(&[], |s| s.table(13).unwrap().is_empty()));
}

#[test]
#[should_panic = "field lies inside the record"]
fn reading_beyond_a_record_is_a_bug_in_the_reader() {
    let bytes = artifact(|root| root.bytes(&[0; 8]));
    let [section] = open(&bytes, KIND, 1).unwrap().exactly().unwrap();
    let _ = section.table(8).unwrap().get(0).unwrap().u64(1);
}

#[test]
#[should_panic = "field lies inside the record"]
fn writing_beyond_a_record_is_a_bug_in_the_writer() {
    TableWriter::new(4).push(|r| r.u32(1, 0));
}

#[test]
fn nested_sections() {
    let mut inner = SectionsWriter::new();
    inner.str("a");
    inner.bytes(&[]);
    inner.str("bcd");
    let bytes = artifact(|root| {
        root.sections(&inner);
        root.sections(&SectionsWriter::new());
    });
    let [nested, empty] = open(&bytes, KIND, 1).unwrap().exactly().unwrap();
    let nested = nested.sections().unwrap();
    let texts: Vec<&str> = nested.iter().map(|s| s.str().unwrap()).collect();
    assert_eq!(texts, ["a", "", "bcd"]);
    assert_eq!(nested.get(2).unwrap().str(), Ok("bcd"));
    assert!(nested.get(3).is_none());
    assert!(empty.sections().unwrap().is_empty());
    assert!(malformed(&nested.exactly::<2>()));
}

#[test]
fn section_lists_have_one_encoding() {
    // count, ends, padding to 8, then sections at multiples of 8.
    let list = |head: &[u32], data: &[u8]| [words(head), data.to_vec()].concat();
    let (a_then_b, nonzero_gap) = ([b'a', 0, 0, 0, 0, 0, 0, 0, b'b'], [b'a', 0, 0, 1, 0, 0, 0, 0, b'b']);
    assert!(with_section(&list(&[2, 1, 9, 0], &a_then_b), |s| s.sections().is_ok()));
    assert!(with_section(&list(&[2, 1, 9, 0], &nonzero_gap), |s| malformed(&s.sections())));
    assert!(with_section(&list(&[2, 1, 9, 5], &a_then_b), |s| malformed(&s.sections())));
    assert!(with_section(&list(&[1, 7], &[0; 4]), |s| malformed(&s.sections())));
    assert!(with_section(&list(&[1, 1], &[0; 2]), |s| malformed(&s.sections())));
    assert!(with_section(&list(&[2, 1, 4, 0], &[0; 4]), |s| malformed(&s.sections())));
    assert!(with_section(&list(&[2, 9, 1, 0], &[0; 9]), |s| malformed(&s.sections())));
    assert!(with_section(&list(&[0, 0], &[]), |s| s.sections().is_ok()));
    assert!(with_section(&list(&[0], &[]), |s| malformed(&s.sections())));
    assert!(with_section(&list(&[u32::MAX], &[]), |s| malformed(&s.sections())));
    assert!(with_section(&[], |s| malformed(&s.sections())));
}

#[test]
fn errors_explain_themselves() {
    assert_eq!(Error::Kind(*b"IN\0X").to_string(), "artifact of another kind: IN\\x00X");
    assert_eq!(Error::Version(4).to_string(), "artifact of unknown version 4");
    assert_eq!(Error::Malformed("why").to_string(), "malformed artifact: why");
}
