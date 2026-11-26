//! Checking artifacts and viewing their sections.

use std::str;

use tx0_fingerprint::Fingerprint;

use crate::{ALIGN, CHECKSUM_DOMAIN, CHECKSUM_LEN, Error, HEADER_LEN, MAGIC};

/// Checks that `bytes` are an intact artifact of `kind` and `version`, and returns its root
/// list of sections.
///
/// # Errors
///
/// If the bytes are not such an artifact, or are damaged.
pub fn open(bytes: &[u8], kind: [u8; 4], version: u32) -> Result<Sections<'_>, Error> {
    if bytes.len() < HEADER_LEN + CHECKSUM_LEN {
        return Err(Error::Truncated);
    }
    let field = |at| word(bytes, at).ok_or(Error::Truncated);
    if field(0)? != MAGIC {
        return Err(Error::NotAnArtifact);
    }
    let found = field(4)?;
    if found != kind {
        return Err(Error::Kind(found));
    }
    let length = to_usize(u32::from_le_bytes(field(12)?));
    if length > bytes.len() {
        return Err(Error::Truncated);
    }
    if length < bytes.len() {
        return Err(Error::Malformed("bytes after the checksum"));
    }
    let found = u32::from_le_bytes(field(8)?);
    if found != version {
        return Err(Error::Version(found));
    }
    let (body, checksum) = bytes.split_at(length - CHECKSUM_LEN);
    if Fingerprint::of_bytes(CHECKSUM_DOMAIN, body).as_bytes() != checksum {
        return Err(Error::Checksum);
    }
    Sections::parse(&body[HEADER_LEN..])
}

fn word(bytes: &[u8], at: usize) -> Option<[u8; 4]> {
    bytes.get(at..at.checked_add(4)?)?.try_into().ok()
}

/// Offsets are 32 bits, and every supported platform has at least 32-bit addresses.
fn to_usize(offset: u32) -> usize {
    offset as usize
}

/// A section: bytes whose meaning the artifact kind defines. Each view checks that the
/// bytes have the shape it reads them as.
#[derive(Clone, Copy, Debug)]
pub struct Section<'a>(&'a [u8]);

impl<'a> Section<'a> {
    #[must_use]
    pub fn bytes(self) -> &'a [u8] {
        self.0
    }

    /// The section as one string.
    ///
    /// # Errors
    ///
    /// If it is not UTF-8.
    pub fn str(self) -> Result<&'a str, Error> {
        str::from_utf8(self.0).map_err(|_| Error::Malformed("string is not UTF-8"))
    }

    /// # Errors
    ///
    /// If the length is not a multiple of 4.
    pub fn u32s(self) -> Result<U32s<'a>, Error> {
        U32s::parse(self.0)
    }

    /// # Errors
    ///
    /// If the length is not a multiple of 8.
    pub fn u64s(self) -> Result<U64s<'a>, Error> {
        U64s::parse(self.0)
    }

    /// # Errors
    ///
    /// If the section is not a pool of strings.
    pub fn strings(self) -> Result<Strings<'a>, Error> {
        Strings::parse(self.0)
    }

    /// The section as a table of records of `record_size` bytes.
    ///
    /// # Errors
    ///
    /// If the length is not a multiple of `record_size`.
    ///
    /// # Panics
    ///
    /// If `record_size` is zero.
    pub fn table(self, record_size: usize) -> Result<Table<'a>, Error> {
        Table::parse(self.0, record_size)
    }

    /// The section as a nested list of sections. Views never recurse, so reading nested
    /// lists costs no stack; a reader of recursive data should bound its own depth.
    ///
    /// # Errors
    ///
    /// If the section is not a list of sections.
    pub fn sections(self) -> Result<Sections<'a>, Error> {
        Sections::parse(self.0)
    }
}

/// A list of sections.
#[derive(Clone, Copy, Debug)]
pub struct Sections<'a> {
    /// Checked to be in order, each end at or after the aligned end of the previous one,
    /// and the last one at the end of `data`.
    ends: U32s<'a>,
    data: &'a [u8],
}

impl<'a> Sections<'a> {
    fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        const TRUNCATED: Error = Error::Malformed("section list is truncated");
        let count = word(bytes, 0).map(u32::from_le_bytes).ok_or(TRUNCATED)?;
        let ends_end = to_usize(count).checked_mul(4).and_then(|n| n.checked_add(4)).ok_or(TRUNCATED)?;
        let header_len = ends_end.checked_next_multiple_of(ALIGN).ok_or(TRUNCATED)?;
        let (Some(ends), Some(padding), Some(data)) =
            (bytes.get(4..ends_end), bytes.get(ends_end..header_len), bytes.get(header_len..))
        else {
            return Err(TRUNCATED);
        };
        let ends = U32s::parse(ends)?;
        if !is_zero(padding) {
            return Err(Error::Malformed("nonzero padding in section list"));
        }
        let mut previous = 0usize;
        for end in ends.iter().map(to_usize) {
            let start = previous.next_multiple_of(ALIGN);
            if start > end || end > data.len() {
                return Err(Error::Malformed("section out of order or out of bounds"));
            }
            if !is_zero(&data[previous..start]) {
                return Err(Error::Malformed("nonzero padding between sections"));
            }
            previous = end;
        }
        if previous != data.len() {
            return Err(Error::Malformed("bytes after the last section"));
        }
        Ok(Self { ends, data })
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.ends.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    #[must_use]
    pub fn get(&self, index: usize) -> Option<Section<'a>> {
        let end = to_usize(self.ends.get(index)?);
        let start = index
            .checked_sub(1)
            .and_then(|i| self.ends.get(i))
            .map_or(0, |e| to_usize(e).next_multiple_of(ALIGN));
        Some(Section(&self.data[start..end]))
    }

    #[must_use]
    pub fn iter(&self) -> impl ExactSizeIterator<Item = Section<'a>> + 'a {
        let (data, mut previous) = (self.data, 0usize);
        self.ends.iter().map(move |end| {
            let (start, end) = (previous.next_multiple_of(ALIGN), to_usize(end));
            previous = end;
            Section(&data[start..end])
        })
    }

    /// The sections of a list that must have exactly `N` of them, as an artifact kind with
    /// a fixed set of sections has:
    ///
    /// ```
    /// # fn read(sections: tx0_format::Sections<'_>) -> Result<(), tx0_format::Error> {
    /// let [names, sizes] = sections.exactly()?;
    /// # Ok(()) }
    /// ```
    ///
    /// # Errors
    ///
    /// If the list has another number of sections.
    pub fn exactly<const N: usize>(&self) -> Result<[Section<'a>; N], Error> {
        if self.len() != N {
            return Err(Error::Malformed("unexpected number of sections"));
        }
        let mut out = [Section(&[]); N];
        for (slot, section) in out.iter_mut().zip(self.iter()) {
            *slot = section;
        }
        Ok(out)
    }
}

fn is_zero(bytes: &[u8]) -> bool {
    bytes.iter().all(|&b| b == 0)
}

macro_rules! array {
    ($name:ident, $int:ty, $width:literal) => {
        #[doc = concat!("An array of little-endian `", stringify!($int), "` values.")]
        #[derive(Clone, Copy, Debug)]
        pub struct $name<'a>(&'a [[u8; $width]]);

        impl<'a> $name<'a> {
            fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
                match bytes.as_chunks() {
                    (items, []) => Ok(Self(items)),
                    _ => Err(Error::Malformed(concat!(
                        "length of a ",
                        stringify!($int),
                        " array is not a multiple of ",
                        $width
                    ))),
                }
            }

            #[must_use]
            pub fn len(&self) -> usize {
                self.0.len()
            }

            #[must_use]
            pub fn is_empty(&self) -> bool {
                self.0.is_empty()
            }

            #[must_use]
            pub fn get(&self, index: usize) -> Option<$int> {
                self.0.get(index).map(|bytes| <$int>::from_le_bytes(*bytes))
            }

            pub fn iter(&self) -> impl DoubleEndedIterator<Item = $int> + ExactSizeIterator + 'a {
                self.0.iter().map(|bytes| <$int>::from_le_bytes(*bytes))
            }
        }
    };
}

array!(U32s, u32, 4);
array!(U64s, u64, 8);

/// A pool of strings, addressed by index. Laid out as a count, the end of each string
/// within the text as `u32`, and the text, which is UTF-8 as a whole.
#[derive(Clone, Copy, Debug)]
pub struct Strings<'a> {
    /// Checked to be in order, on character boundaries, and the last one at the end of
    /// `text`.
    ends: U32s<'a>,
    text: &'a str,
}

impl<'a> Strings<'a> {
    fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        const TRUNCATED: Error = Error::Malformed("string pool is truncated");
        let count = word(bytes, 0).map(u32::from_le_bytes).ok_or(TRUNCATED)?;
        let text_start = to_usize(count).checked_mul(4).and_then(|n| n.checked_add(4)).ok_or(TRUNCATED)?;
        let (Some(ends), Some(text)) = (bytes.get(4..text_start), bytes.get(text_start..)) else {
            return Err(TRUNCATED);
        };
        let ends = U32s::parse(ends)?;
        let text = str::from_utf8(text).map_err(|_| Error::Malformed("string pool is not UTF-8"))?;
        let mut previous = 0;
        for end in ends.iter().map(to_usize) {
            if end < previous || !text.is_char_boundary(end) {
                return Err(Error::Malformed("string out of order or not on a character boundary"));
            }
            previous = end;
        }
        if previous != text.len() {
            return Err(Error::Malformed("text after the last string"));
        }
        Ok(Self { ends, text })
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.ends.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    #[must_use]
    pub fn get(&self, index: usize) -> Option<&'a str> {
        let end = to_usize(self.ends.get(index)?);
        let start = index.checked_sub(1).and_then(|i| self.ends.get(i)).map_or(0, to_usize);
        Some(&self.text[start..end])
    }

    #[must_use]
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &'a str> + 'a {
        let (text, mut previous) = (self.text, 0);
        self.ends.iter().map(move |end| {
            let (start, end) = (previous, to_usize(end));
            previous = end;
            &text[start..end]
        })
    }
}

/// A table of records that all have the same size.
#[derive(Clone, Copy, Debug)]
pub struct Table<'a> {
    record_size: usize,
    /// Checked to be a whole number of records.
    data: &'a [u8],
}

impl<'a> Table<'a> {
    fn parse(data: &'a [u8], record_size: usize) -> Result<Self, Error> {
        assert!(record_size > 0, "records must not be empty");
        if !data.len().is_multiple_of(record_size) {
            return Err(Error::Malformed("table length is not a multiple of its record size"));
        }
        Ok(Self { record_size, data })
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.data.len() / self.record_size
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    #[must_use]
    pub fn get(&self, index: usize) -> Option<Record<'a>> {
        let start = index.checked_mul(self.record_size)?;
        self.data.get(start..start + self.record_size).map(Record)
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = Record<'a>> + 'a {
        self.data.chunks_exact(self.record_size).map(Record)
    }
}

/// One record of a [`Table`]. Fields are read at offsets that the artifact kind defines.
///
/// The accessors panic if a field reaches beyond the record. That depends only on the
/// offsets in the reading code, never on the input, since every record of a table has the
/// size the table was opened with.
#[derive(Clone, Copy, Debug)]
pub struct Record<'a>(&'a [u8]);

impl<'a> Record<'a> {
    #[must_use]
    pub fn as_bytes(&self) -> &'a [u8] {
        self.0
    }

    /// The `N` bytes at `at`.
    ///
    /// # Panics
    ///
    /// If they reach beyond the record.
    #[must_use]
    pub fn bytes<const N: usize>(&self, at: usize) -> &'a [u8; N] {
        self.0.get(at..).and_then(<[u8]>::first_chunk).expect("field lies inside the record")
    }

    /// # Panics
    ///
    /// If `at` is beyond the record.
    #[must_use]
    pub fn u8(&self, at: usize) -> u8 {
        self.bytes::<1>(at)[0]
    }

    /// # Panics
    ///
    /// If the field reaches beyond the record.
    #[must_use]
    pub fn u32(&self, at: usize) -> u32 {
        u32::from_le_bytes(*self.bytes(at))
    }

    /// # Panics
    ///
    /// If the field reaches beyond the record.
    #[must_use]
    pub fn u64(&self, at: usize) -> u64 {
        u64::from_le_bytes(*self.bytes(at))
    }

    /// # Panics
    ///
    /// If the field reaches beyond the record.
    #[must_use]
    pub fn i64(&self, at: usize) -> i64 {
        i64::from_le_bytes(*self.bytes(at))
    }
}
