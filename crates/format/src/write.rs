//! Building artifacts.

use tx0_fingerprint::Fingerprint;

use crate::{ALIGN, CHECKSUM_DOMAIN, MAGIC};

/// Builds a list of sections, in the order they are added. The root list becomes an
/// artifact with [`SectionsWriter::finish`].
#[derive(Clone, Debug, Default)]
pub struct SectionsWriter {
    ends: Vec<usize>,
    data: Vec<u8>,
}

impl SectionsWriter {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.ends.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    /// Adds a section of raw bytes.
    pub fn bytes(&mut self, bytes: &[u8]) {
        self.push(|out| out.extend_from_slice(bytes));
    }

    /// Adds a section holding one string.
    pub fn str(&mut self, text: &str) {
        self.bytes(text.as_bytes());
    }

    pub fn u32s(&mut self, values: impl IntoIterator<Item = u32>) {
        self.push(|out| out.extend(values.into_iter().flat_map(u32::to_le_bytes)));
    }

    pub fn u64s(&mut self, values: impl IntoIterator<Item = u64>) {
        self.push(|out| out.extend(values.into_iter().flat_map(u64::to_le_bytes)));
    }

    /// Adds a pool of strings, read back by index with [`Strings`](crate::Strings).
    ///
    /// # Panics
    ///
    /// If the strings add up to 4 GiB or more.
    pub fn strings<'s>(&mut self, strings: impl IntoIterator<Item = &'s str>) {
        let strings: Vec<&str> = strings.into_iter().collect();
        self.push(|out| {
            out.extend_from_slice(&offset(strings.len()).to_le_bytes());
            let mut end = 0;
            for text in &strings {
                end += text.len();
                out.extend_from_slice(&offset(end).to_le_bytes());
            }
            for text in &strings {
                out.extend_from_slice(text.as_bytes());
            }
        });
    }

    pub fn table(&mut self, table: &TableWriter) {
        self.bytes(&table.data);
    }

    /// Adds a nested list of sections.
    ///
    /// # Panics
    ///
    /// If the nested list is 4 GiB or larger.
    pub fn sections(&mut self, nested: &Self) {
        self.push(|out| nested.write_to(out));
    }

    /// Starts a section at the next aligned position and ends it after `write`.
    fn push(&mut self, write: impl FnOnce(&mut Vec<u8>)) {
        let start = self.data.len().next_multiple_of(ALIGN);
        self.data.resize(start, 0);
        write(&mut self.data);
        self.ends.push(self.data.len());
    }

    /// Appends the list to `out`, which must end at an aligned position.
    fn write_to(&self, out: &mut Vec<u8>) {
        let start = out.len();
        out.extend_from_slice(&offset(self.ends.len()).to_le_bytes());
        for &end in &self.ends {
            out.extend_from_slice(&offset(end).to_le_bytes());
        }
        out.resize(start + (out.len() - start).next_multiple_of(ALIGN), 0);
        out.extend_from_slice(&self.data);
    }

    /// The artifact of `kind` and `version` with this list as its root.
    ///
    /// # Panics
    ///
    /// If the artifact would be 4 GiB or larger.
    #[must_use]
    pub fn finish(&self, kind: [u8; 4], version: u32) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.data.len() + 64);
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&kind);
        out.extend_from_slice(&version.to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        self.write_to(&mut out);
        let length = offset(out.len() + 32);
        out[12..16].copy_from_slice(&length.to_le_bytes());
        let checksum = Fingerprint::of_bytes(CHECKSUM_DOMAIN, &out);
        out.extend_from_slice(checksum.as_bytes());
        out
    }
}

fn offset(n: usize) -> u32 {
    u32::try_from(n).expect("artifacts are smaller than 4 GiB")
}

/// Builds a table of records of a fixed size.
#[derive(Clone, Debug)]
pub struct TableWriter {
    record_size: usize,
    data: Vec<u8>,
}

impl TableWriter {
    /// # Panics
    ///
    /// If `record_size` is zero.
    #[must_use]
    pub fn new(record_size: usize) -> Self {
        assert!(record_size > 0, "records must not be empty");
        Self { record_size, data: Vec::new() }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.data.len() / self.record_size
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Adds a record, zeroed, and lets `write` set its fields.
    pub fn push(&mut self, write: impl FnOnce(&mut RecordWriter<'_>)) {
        let start = self.data.len();
        self.data.resize(start + self.record_size, 0);
        write(&mut RecordWriter(&mut self.data[start..]));
    }
}

/// The fields of a record being written, at the same offsets that
/// [`Record`](crate::Record) reads them from.
#[derive(Debug)]
pub struct RecordWriter<'a>(&'a mut [u8]);

impl RecordWriter<'_> {
    /// # Panics
    ///
    /// If the bytes reach beyond the record.
    pub fn bytes(&mut self, at: usize, bytes: &[u8]) {
        self.0
            .get_mut(at..)
            .and_then(|rest| rest.get_mut(..bytes.len()))
            .expect("field lies inside the record")
            .copy_from_slice(bytes);
    }

    /// # Panics
    ///
    /// If `at` is beyond the record.
    pub fn u8(&mut self, at: usize, value: u8) {
        self.bytes(at, &[value]);
    }

    /// # Panics
    ///
    /// If the field reaches beyond the record.
    pub fn u32(&mut self, at: usize, value: u32) {
        self.bytes(at, &value.to_le_bytes());
    }

    /// # Panics
    ///
    /// If the field reaches beyond the record.
    pub fn u64(&mut self, at: usize, value: u64) {
        self.bytes(at, &value.to_le_bytes());
    }

    /// # Panics
    ///
    /// If the field reaches beyond the record.
    pub fn i64(&mut self, at: usize, value: i64) {
        self.bytes(at, &value.to_le_bytes());
    }
}
