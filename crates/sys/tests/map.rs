//! Memory maps through the public interface, on every system: mapped where there is
//! `mmap`, read into memory elsewhere, with the same bytes either way.

use std::fs::File;
use std::io::Write;

use tx0_sys::Map;
use tx0_testkit::TempDir;

fn file_with(dir: &TempDir, name: &str, bytes: &[u8]) -> File {
    let path = dir.path().join(name);
    File::create(&path).unwrap().write_all(bytes).unwrap();
    File::open(path).unwrap()
}

#[test]
fn a_map_shows_its_bytes_through_every_view() {
    let dir = TempDir::new();
    let bytes: Vec<u8> = (0..=255u8).cycle().take(3 * 4096 + 17).collect();
    let file = file_with(&dir, "data", &bytes);
    let map = Map::of(&file).unwrap();
    assert_eq!(&map[..], &bytes[..]);
    assert_eq!(map.as_ref(), &bytes[..]);
    assert_eq!(format!("{map:?}"), format!("Map {{ len: {} }}", bytes.len()));
    // Released pages read the same again.
    map.release();
    assert_eq!(map[4096], bytes[4096]);
    assert_eq!(map.last(), bytes.last());
}

#[test]
fn maps_can_be_shared_between_threads() {
    let dir = TempDir::new();
    let file = file_with(&dir, "shared", &[7u8; 10_000]);
    let map = std::sync::Arc::new(Map::of(&file).unwrap());
    let sums: Vec<u64> = (0..4)
        .map(|_| {
            let map = std::sync::Arc::clone(&map);
            std::thread::spawn(move || map.iter().map(|&b| u64::from(b)).sum())
        })
        .map(|t| t.join().unwrap())
        .collect();
    assert_eq!(sums, [70_000; 4]);
}

#[test]
fn an_empty_file_or_prefix_maps_to_no_bytes() {
    let dir = TempDir::new();
    let empty = file_with(&dir, "empty", b"");
    let map = Map::of(&empty).unwrap();
    assert!(map.is_empty());
    assert_eq!(format!("{map:?}"), "Map { len: 0 }");
    map.release();
    let full = file_with(&dir, "full", b"abc");
    assert!(Map::new(&full, 0).unwrap().is_empty());
}

/// Where bytes are read instead of mapped, asking for more than the file holds is an error
/// rather than a short map.
#[cfg(not(unix))]
#[test]
fn a_length_past_the_end_is_refused_where_bytes_are_read() {
    let dir = TempDir::new();
    let file = file_with(&dir, "short", b"abc");
    assert_eq!(Map::new(&file, 10).unwrap_err().kind(), std::io::ErrorKind::UnexpectedEof);
}

/// On 32-bit systems a length beyond the address space cannot be mapped.
#[cfg(target_pointer_width = "32")]
#[test]
fn a_length_beyond_the_address_space_is_refused() {
    let dir = TempDir::new();
    let file = file_with(&dir, "big", b"abc");
    assert_eq!(Map::new(&file, u64::MAX).unwrap_err().kind(), std::io::ErrorKind::OutOfMemory);
}
