//! Pins the byte layout. A change to this snapshot changes the format of every artifact.

use std::fmt::Write;

use tx0_format::{SectionsWriter, TableWriter};
use tx0_testkit::snapshot;

fn hex_dump(bytes: &[u8]) -> String {
    let mut out = String::new();
    for (i, line) in bytes.chunks(16).enumerate() {
        let hex: Vec<String> = line.iter().map(|b| format!("{b:02x}")).collect();
        let _ = writeln!(out, "{:04x}  {}", i * 16, hex.join(" "));
    }
    out
}

#[test]
fn layout_is_pinned() {
    let mut inner = SectionsWriter::new();
    inner.u64s([u64::MAX]);
    let mut table = TableWriter::new(3);
    table.push(|r| r.bytes(0, b"abc"));
    let mut root = SectionsWriter::new();
    root.str("tx0");
    root.u32s([1, 2]);
    root.strings(["a", "bc"]);
    root.table(&table);
    root.sections(&inner);
    snapshot("layout", &hex_dump(&root.finish(*b"DEMO", 1)));
}
