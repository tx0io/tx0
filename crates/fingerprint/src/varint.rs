//! Unsigned integers in seven-bit groups, low group first, the high bit set on every group
//! but the last: the encoding of the binary formats that the caches and the last-run
//! record write.

/// Appends `n` to `out`.
pub fn put(out: &mut Vec<u8>, mut n: u64) {
    while n >= 0x80 {
        out.push(u8::try_from(n & 0x7f).unwrap_or(0) | 0x80);
        n >>= 7;
    }
    out.push(u8::try_from(n).unwrap_or(0));
}

/// Reads a number from the front of `bytes` and advances past it; `None` if `bytes` ends
/// first or the number has more than ten groups.
pub fn take(bytes: &mut &[u8]) -> Option<u64> {
    let mut n = 0u64;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = bytes.split_first()?;
        *bytes = rest;
        n |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(n);
        }
    }
    None
}
