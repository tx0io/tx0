//! The width table of the terminal interface, generated from the Unicode Character
//! Database so that it can be checked in and needs nothing at run time.
//!
//! `cargo xtask unicode DIR` reads `UnicodeData.txt`, `EastAsianWidth.txt` and
//! `emoji-data.txt` from `DIR` and writes `crates/tui/src/width_table.rs`:
//!
//! - zero width: nonspacing and enclosing marks, format characters except the soft hyphen,
//!   and the Hangul vowels and finals that join a syllable;
//! - two columns: East Asian wide and fullwidth characters, the blocks that UAX #11 says
//!   default to wide, and characters presented as emoji by default;
//! - pictographs, which a variation selector or a joiner can turn into a wide emoji.
//!
//! Ambiguous characters count as narrow, as terminals outside East Asian locales show them.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

const OUTPUT: &str = "crates/tui/src/width_table.rs";

pub(crate) fn run(root: &Path, dir: &Path) -> Vec<String> {
    let read =
        |name: &str| fs::read_to_string(dir.join(name)).map_err(|e| format!("cannot read {name}: {e}"));
    let (data, widths, emoji) =
        match (read("UnicodeData.txt"), read("EastAsianWidth.txt"), read("emoji-data.txt")) {
            (Ok(a), Ok(b), Ok(c)) => (a, b, c),
            (a, b, c) => return [a.err(), b.err(), c.err()].into_iter().flatten().collect(),
        };
    let version = widths
        .lines()
        .next()
        .and_then(|line| line.trim_start_matches("# ").strip_prefix("EastAsianWidth-"))
        .and_then(|rest| rest.strip_suffix(".txt"))
        .unwrap_or("unknown")
        .to_owned();
    let text = render(&version, &tables(&data, &widths, &emoji));
    match fs::write(root.join(OUTPUT), text) {
        Ok(()) => Vec::new(),
        Err(error) => vec![format!("cannot write {OUTPUT}: {error}")],
    }
}

pub(crate) struct Tables {
    zero: Vec<(u32, u32)>,
    wide: Vec<(u32, u32)>,
    pictographic: Vec<(u32, u32)>,
}

pub(crate) fn tables(data: &str, widths: &str, emoji: &str) -> Tables {
    let mut zero = BTreeSet::new();
    let mut first: Option<u32> = None;
    for line in data.lines() {
        let fields: Vec<&str> = line.split(';').collect();
        let (Some(code), Some(name), Some(category)) = (fields.first(), fields.get(1), fields.get(2)) else {
            continue;
        };
        let Ok(code) = u32::from_str_radix(code, 16) else { continue };
        let range = if name.ends_with(", First>") {
            first = Some(code);
            continue;
        } else if name.ends_with(", Last>") {
            first.take().unwrap_or(code)..=code
        } else {
            code..=code
        };
        if matches!(*category, "Mn" | "Me") || (*category == "Cf" && code != 0xAD) {
            zero.extend(range);
        }
    }
    // Hangul medial vowels and final consonants combine with the preceding jamo.
    zero.extend(0x1160..=0x11FF);
    zero.extend(0xD7B0..=0xD7FF);

    let mut wide = BTreeSet::new();
    // Unassigned code points in these blocks default to wide (UAX #11).
    for range in [0x3400..=0x4DBF, 0x4E00..=0x9FFF, 0xF900..=0xFAFF, 0x20000..=0x2FFFD, 0x30000..=0x3FFFD] {
        wide.extend(range);
    }
    let mut narrow = BTreeSet::new();
    for (range, value) in property_lines(widths) {
        match value {
            "W" | "F" => wide.extend(range),
            _ => narrow.extend(range),
        }
    }
    let wide: BTreeSet<u32> = wide.difference(&narrow).copied().collect();
    let mut wide = wide;
    let mut pictographic = BTreeSet::new();
    for (range, value) in property_lines(emoji) {
        match value {
            "Emoji_Presentation" => wide.extend(range),
            "Extended_Pictographic" => pictographic.extend(range),
            _ => {}
        }
    }
    let wide: BTreeSet<u32> = wide.difference(&zero).copied().collect();
    Tables { zero: ranges(&zero), wide: ranges(&wide), pictographic: ranges(&pictographic) }
}

/// The ranges and values of a property file: `0000..001F ; N # comment`.
fn property_lines(text: &str) -> impl Iterator<Item = (std::ops::RangeInclusive<u32>, &str)> {
    text.lines().filter_map(|line| {
        let line = line.split('#').next()?.trim();
        let (codes, value) = line.split_once(';')?;
        let (start, end) = codes.trim().split_once("..").unwrap_or((codes.trim(), codes.trim()));
        let start = u32::from_str_radix(start, 16).ok()?;
        let end = u32::from_str_radix(end, 16).ok()?;
        Some((start..=end, value.trim()))
    })
}

fn ranges(set: &BTreeSet<u32>) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for &code in set {
        match out.last_mut() {
            Some((_, end)) if *end + 1 == code => *end = code,
            _ => out.push((code, code)),
        }
    }
    out
}

fn render(version: &str, tables: &Tables) -> String {
    let mut out = format!(
        "//! Character widths from Unicode {version}, written by `cargo xtask unicode`. Do not edit.\n\n"
    );
    for (name, doc, list) in [
        ("ZERO", "Characters that take no column of their own.", &tables.zero),
        ("WIDE", "Characters that take two columns.", &tables.wide),
        ("PICTOGRAPHIC", "Pictographs, which can start an emoji sequence.", &tables.pictographic),
    ] {
        let _ = writeln!(out, "/// {doc}");
        let _ = writeln!(out, "pub(crate) const {name}: &[(u32, u32)] = &[");
        for (start, end) in list {
            let _ = writeln!(out, "    (0x{start:04X}, 0x{end:04X}),");
        }
        out.push_str("];\n\n");
    }
    out.pop();
    out
}

#[cfg(test)]
mod tests {
    use super::tables;

    #[test]
    fn categories_and_widths_become_ranges() {
        let data =
            "0041;A;Lu;;;;;\n0300;GRAVE;Mn;;;;;\n0301;ACUTE;Mn;;;;;\n00AD;SOFT;Cf;;;;;\n200B;ZWSP;Cf;;;;;\n";
        let widths = "# EastAsianWidth-17.0.0.txt\n1100..115F ; W # jamo\n3400 ; N\nFF01 ; F\n";
        let emoji = "231A..231B ; Emoji_Presentation # watch\n2764 ; Extended_Pictographic\n";
        let t = tables(data, widths, emoji);
        assert!(t.zero.contains(&(0x300, 0x301)));
        assert!(t.zero.contains(&(0x200B, 0x200B)));
        assert!(!t.zero.iter().any(|&(a, b)| (a..=b).contains(&0xAD)), "the soft hyphen is visible");
        assert!(t.wide.contains(&(0x1100, 0x115F)));
        assert!(t.wide.contains(&(0x231A, 0x231B)));
        assert!(t.wide.contains(&(0xFF01, 0xFF01)));
        assert!(t.wide.contains(&(0x3401, 0x4DBF)), "an explicit narrow value wins over the block default");
        assert_eq!(t.pictographic, [(0x2764, 0x2764)]);
    }
}
