//! A small LZ77 compression for kept reports.
//!
//! Reports repeat themselves: rule ids, paths, messages and the keys of every finding come
//! again and again. Replacing each repeat by a reference to where it was seen before makes
//! a report of a million findings small enough to keep, and reading it back costs a copy.
//!
//! The output is a sequence of steps, each a run of literal bytes and then a copy of earlier
//! output: `literals: varint, bytes, distance: varint, length: varint`. A distance of zero
//! ends the stream after its literals. Copies may overlap what they produce, as in a run of
//! one repeated byte.

/// Copies shorter than this cost more to describe than to store.
const MIN_MATCH: usize = 4;

/// How far back a copy may reach.
const WINDOW: usize = 1 << 20;

/// Bits of the table of positions by the hash of four bytes.
const TABLE_BITS: u32 = 16;

/// Compresses `input`.
#[must_use]
pub(crate) fn compress(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() / 4 + 16);
    let mut table = vec![u32::MAX; 1 << TABLE_BITS];
    let mut literal_start = 0;
    let mut at = 0;
    // After a run of bytes without a match, steps grow, as in LZ4: data that does not
    // repeat is passed over quickly.
    let mut misses = 0usize;
    while at + MIN_MATCH <= input.len() {
        let slot = hash(&input[at..at + MIN_MATCH]);
        let candidate = table[slot];
        table[slot] = u32::try_from(at).unwrap_or(u32::MAX);
        let candidate = candidate as usize;
        if candidate != u32::MAX as usize
            && at - candidate <= WINDOW
            && input[candidate..candidate + MIN_MATCH] == input[at..at + MIN_MATCH]
        {
            let length = MIN_MATCH + common_prefix(&input[candidate + MIN_MATCH..], &input[at + MIN_MATCH..]);
            push_varint(&mut out, (at - literal_start) as u64);
            out.extend_from_slice(&input[literal_start..at]);
            push_varint(&mut out, (at - candidate) as u64);
            push_varint(&mut out, length as u64);
            // The position just before the end of the copy is remembered too, so that what
            // follows a repeat is found again in the next.
            let end = at + length;
            if end >= 2 && end - 2 > at && end - 2 + MIN_MATCH <= input.len() {
                table[hash(&input[end - 2..end - 2 + MIN_MATCH])] =
                    u32::try_from(end - 2).unwrap_or(u32::MAX);
            }
            at = end;
            literal_start = at;
            misses = 0;
        } else {
            misses += 1;
            at += 1 + (misses >> 5);
        }
    }
    push_varint(&mut out, (input.len() - literal_start) as u64);
    out.extend_from_slice(&input[literal_start..]);
    push_varint(&mut out, 0);
    out
}

/// Decompresses what [`compress`] wrote, or `None` if it is not such a stream.
#[must_use]
pub(crate) fn decompress(input: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 4);
    let mut at = 0;
    loop {
        let literals = usize::try_from(read_varint(input, &mut at)?).ok()?;
        out.extend_from_slice(input.get(at..at.checked_add(literals)?)?);
        at += literals;
        let distance = usize::try_from(read_varint(input, &mut at)?).ok()?;
        if distance == 0 {
            return (at == input.len()).then_some(out);
        }
        let length = usize::try_from(read_varint(input, &mut at)?).ok()?;
        let start = out.len().checked_sub(distance)?;
        if length > input.len().saturating_mul(1 << 12).max(1 << 20) {
            return None;
        }
        if distance >= length {
            out.extend_from_within(start..start + length);
        } else {
            // The copy overlaps what it produces, as a run of one repeated piece does.
            for i in 0..length {
                let byte = out[start + i];
                out.push(byte);
            }
        }
    }
}

/// Bytes compressed apart from each other by [`compress_blocks`]: large enough that the
/// window of each block sees nearly all it would see in one stream.
const BLOCK: usize = 8 << 20;

/// Compresses `input` in blocks of [`BLOCK`] bytes on all cores: a count of blocks, then each
/// block's compressed length and stream as [`compress`] writes it.
#[must_use]
pub(crate) fn compress_blocks(input: &[u8]) -> Vec<u8> {
    let blocks: Vec<&[u8]> = input.chunks(BLOCK).collect();
    compress_pieces(&blocks)
}

/// Compresses `pieces`, which follow each other, each as one block of [`compress_blocks`]'s
/// form, on all cores.
#[must_use]
pub(crate) fn compress_pieces(pieces: &[&[u8]]) -> Vec<u8> {
    let packed = tx0_parallel::try_map(pieces, tx0_parallel::threads(), |block| {
        Ok::<_, std::convert::Infallible>(compress(block))
    });
    let packed = match packed {
        Ok(packed) => packed,
        Err(never) => match never {},
    };
    let mut out = Vec::with_capacity(packed.iter().map(|p| p.len() + 10).sum::<usize>() + 10);
    push_varint(&mut out, packed.len() as u64);
    for block in &packed {
        push_varint(&mut out, block.len() as u64);
        out.extend_from_slice(block);
    }
    out
}

/// Decompresses what [`compress_blocks`] wrote, on all cores, or `None` if it is not such
/// a stream.
#[must_use]
pub(crate) fn decompress_blocks(input: &[u8]) -> Option<Vec<u8>> {
    let mut at = 0;
    let count = usize::try_from(read_varint(input, &mut at)?).ok()?;
    let mut blocks = Vec::with_capacity(count.min(input.len()));
    for _ in 0..count {
        let len = usize::try_from(read_varint(input, &mut at)?).ok()?;
        blocks.push(input.get(at..at.checked_add(len)?)?);
        at += len;
    }
    if at != input.len() {
        return None;
    }
    let unpacked =
        tx0_parallel::try_map(&blocks, tx0_parallel::threads(), |block| decompress(block).ok_or(()));
    Some(unpacked.ok()?.concat())
}

/// How many bytes `a` and `b` have in common at their start, eight at a time.
fn common_prefix(a: &[u8], b: &[u8]) -> usize {
    let limit = a.len().min(b.len());
    let mut n = 0;
    while n + 8 <= limit {
        let x = u64::from_le_bytes(a[n..n + 8].try_into().unwrap_or_default())
            ^ u64::from_le_bytes(b[n..n + 8].try_into().unwrap_or_default());
        if x != 0 {
            return n + (x.trailing_zeros() / 8) as usize;
        }
        n += 8;
    }
    while n < limit && a[n] == b[n] {
        n += 1;
    }
    n
}

#[allow(clippy::cast_possible_truncation)]
fn hash(bytes: &[u8]) -> usize {
    let word = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    (word.wrapping_mul(0x9e37_79b1) >> (32 - TABLE_BITS)) as usize
}

fn push_varint(out: &mut Vec<u8>, mut n: u64) {
    while n >= 0x80 {
        out.push(u8::try_from(n & 0x7f).unwrap_or(0) | 0x80);
        n >>= 7;
    }
    out.push(u8::try_from(n).unwrap_or(0));
}

fn read_varint(input: &[u8], at: &mut usize) -> Option<u64> {
    let mut n = 0u64;
    for shift in (0..64).step_by(7) {
        let byte = *input.get(*at)?;
        *at += 1;
        n |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Some(n);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{BLOCK, compress, compress_blocks, compress_pieces, decompress, decompress_blocks};

    #[test]
    fn texts_come_back_as_they_were() {
        let report = "{\"rule\":\"tx0/go:x\",\"path\":\"a/b.go\",\"message\":\"m\"}\n".repeat(500);
        let cases: [&[u8]; 6] =
            [b"", b"a", b"abc", b"aaaaaaaaaaaaaaaaaaaaaaaaa", b"abcabcabcabcabcabcx", report.as_bytes()];
        for case in cases {
            let packed = compress(case);
            assert_eq!(decompress(&packed).as_deref(), Some(case));
        }
        assert!(compress(report.as_bytes()).len() * 20 < report.len());
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn random_bytes_come_back_and_damage_is_refused_or_harmless() {
        let mut state = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for round in 0..200 {
            let len = (next() % 3000) as usize;
            // Few distinct bytes, so that there are repeats to find.
            let data: Vec<u8> = (0..len).map(|_| b"abcd\n"[(next() % 5) as usize]).collect();
            let packed = compress(&data);
            assert_eq!(decompress(&packed), Some(data), "round {round}");
            if !packed.is_empty() {
                let mut damaged = packed.clone();
                let at = (next() as usize) % damaged.len();
                damaged[at] ^= 1 + (next() % 255) as u8;
                let _ = decompress(&damaged);
                assert_eq!(decompress(&packed[..packed.len() - 1]), None);
            }
        }
    }

    #[test]
    fn blocks_come_back_whole_and_in_order() {
        assert_eq!(decompress_blocks(&compress_blocks(b"")), Some(Vec::new()));
        let mut text = Vec::new();
        let mut n = 0u64;
        while text.len() < 2 * BLOCK + 12_345 {
            n = n.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            text.extend_from_slice(
                format!("{{\"line\":{},\"path\":\"src/{}.go\"}}\n", n >> 40, n % 97).as_bytes(),
            );
        }
        let packed = compress_blocks(&text);
        assert!(packed.len() < text.len() / 2);
        assert_eq!(decompress_blocks(&packed).as_deref(), Some(text.as_slice()));
        assert_eq!(decompress_blocks(&packed[..packed.len() - 1]), None);
        // Pieces of any sizes come back as their concatenation.
        let pieces: Vec<&[u8]> = vec![&text[..10], &text[10..10], &text[10..BLOCK + 3], &text[BLOCK + 3..]];
        assert_eq!(decompress_blocks(&compress_pieces(&pieces)).as_deref(), Some(text.as_slice()));
    }
}
