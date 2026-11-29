//! Read-only memory maps of files.
//!
//! A [`Map`] shows the first bytes of a file as a byte slice without reading them: the
//! operating system loads pages when they are touched and may drop them again under memory
//! pressure, since they can always be read back from the file. Opening a large index this way
//! costs the same as opening a small one.
//!
//! The file must not shrink while it is mapped: touching a page past its new end stops the
//! process. Files that are only ever appended to, replaced by renaming, or deleted are safe;
//! a deleted file stays readable through the map until the map is dropped. On systems
//! without `mmap`, and for empty files, the bytes are read into memory instead.

use std::fs::File;
use std::io;
use std::ops::Deref;

/// The first bytes of a file, mapped read-only.
pub struct Map {
    inner: imp::Inner,
}

impl Map {
    /// Maps the first `len` bytes of `file`. `len` must not exceed the file's length.
    ///
    /// # Errors
    ///
    /// If the system refuses the map, or `len` does not fit the address space.
    pub fn new(file: &File, len: u64) -> io::Result<Self> {
        let len = usize::try_from(len).map_err(|_| io::Error::from(io::ErrorKind::OutOfMemory))?;
        Ok(Self { inner: imp::Inner::new(file, len)? })
    }

    /// Maps the whole file.
    ///
    /// # Errors
    ///
    /// As [`Map::new`], and if the file's length cannot be read.
    pub fn of(file: &File) -> io::Result<Self> {
        Self::new(file, file.metadata()?.len())
    }

    /// Tells the system that the mapped pages will not be needed soon. They stay valid and
    /// are read again from the file when touched, but no longer count as memory of this
    /// process. Does nothing where the system offers no such advice.
    pub fn release(&self) {
        self.inner.release();
    }
}

impl Deref for Map {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        self.inner.bytes()
    }
}

impl AsRef<[u8]> for Map {
    fn as_ref(&self) -> &[u8] {
        self.inner.bytes()
    }
}

impl std::fmt::Debug for Map {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Map").field("len", &self.len()).finish()
    }
}

#[cfg(unix)]
mod imp {
    use std::ffi::{c_int, c_void};
    use std::fs::File;
    use std::io;
    use std::os::fd::AsRawFd;
    use std::ptr::NonNull;

    const PROT_READ: c_int = 1;
    const MAP_SHARED: c_int = 1;
    #[cfg(any(target_os = "linux", target_os = "android"))]
    const MADV_DONTNEED: c_int = 4;

    unsafe extern "C" {
        fn mmap(
            addr: *mut c_void,
            len: usize,
            prot: c_int,
            flags: c_int,
            fd: c_int,
            offset: i64,
        ) -> *mut c_void;
        fn munmap(addr: *mut c_void, len: usize) -> c_int;
        #[cfg(any(target_os = "linux", target_os = "android"))]
        fn madvise(addr: *mut c_void, len: usize, advice: c_int) -> c_int;
    }

    pub(super) enum Inner {
        Mapped { ptr: NonNull<u8>, len: usize },
        Empty,
    }

    // SAFETY: the mapping is read-only and owned by this value alone, so sharing references to
    // its bytes between threads is as safe as sharing a `&[u8]`.
    unsafe impl Send for Inner {}
    // SAFETY: as above; nothing mutates the mapping through `&Inner`.
    unsafe impl Sync for Inner {}

    impl Inner {
        pub(super) fn new(file: &File, len: usize) -> io::Result<Self> {
            if len == 0 {
                return Ok(Self::Empty);
            }
            // SAFETY: a null address lets the system choose where to map; the descriptor is
            // valid while `file` is borrowed, and the mapping keeps its own reference to the
            // file, so it outlives the descriptor.
            let ptr = unsafe { mmap(std::ptr::null_mut(), len, PROT_READ, MAP_SHARED, file.as_raw_fd(), 0) };
            if ptr as isize == -1 {
                return Err(io::Error::last_os_error());
            }
            let ptr = NonNull::new(ptr.cast::<u8>()).ok_or_else(|| io::Error::other("mmap returned null"))?;
            Ok(Self::Mapped { ptr, len })
        }

        pub(super) fn bytes(&self) -> &[u8] {
            match self {
                // SAFETY: `ptr` points at `len` readable bytes for as long as `self` lives,
                // and they are never written through this mapping.
                Self::Mapped { ptr, len } => unsafe { std::slice::from_raw_parts(ptr.as_ptr(), *len) },
                Self::Empty => &[],
            }
        }

        // Only Linux and Android give the pages back; elsewhere this does nothing.
        #[cfg_attr(not(any(target_os = "linux", target_os = "android")), allow(clippy::unused_self))]
        pub(super) fn release(&self) {
            #[cfg(any(target_os = "linux", target_os = "android"))]
            if let Self::Mapped { ptr, len } = self {
                // SAFETY: the range is exactly the mapping. For a shared read-only file
                // mapping, this drops the pages from this process; touching them again reads
                // the same bytes from the file. The result is advice and may be ignored.
                unsafe { madvise(ptr.as_ptr().cast(), *len, MADV_DONTNEED) };
            }
        }
    }

    impl Drop for Inner {
        fn drop(&mut self) {
            if let Self::Mapped { ptr, len } = self {
                // SAFETY: the range is exactly the mapping made in `new`, and no reference to
                // its bytes outlives `self`.
                unsafe { munmap(ptr.as_ptr().cast(), *len) };
            }
        }
    }
}

#[cfg(not(unix))]
mod imp {
    use std::fs::File;
    use std::io::{self, Read, Seek, SeekFrom};

    pub(super) struct Inner(Vec<u8>);

    impl Inner {
        /// Reads from the start of the file, wherever its cursor is, as a map would show it.
        pub(super) fn new(mut file: &File, len: usize) -> io::Result<Self> {
            let mut bytes = Vec::with_capacity(len);
            file.seek(SeekFrom::Start(0))?;
            file.take(len as u64).read_to_end(&mut bytes)?;
            if bytes.len() < len {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            Ok(Self(bytes))
        }

        pub(super) fn bytes(&self) -> &[u8] {
            &self.0
        }

        #[allow(clippy::unused_self)]
        pub(super) fn release(&self) {}
    }
}

#[cfg(test)]
mod tests {
    use super::Map;
    use std::io::Write;

    #[test]
    fn maps_what_the_file_holds() {
        let path = std::env::temp_dir().join(format!("tx0-sys-map-{}", std::process::id()));
        let mut file = std::fs::File::create(&path).unwrap();
        file.write_all(b"hello, map").unwrap();
        drop(file);
        let file = std::fs::File::open(&path).unwrap();
        let map = Map::of(&file).unwrap();
        assert_eq!(&map[..], b"hello, map");
        let prefix = Map::new(&file, 5).unwrap();
        assert_eq!(&prefix[..], b"hello");
        drop(file);
        // The map outlives the handle and the name.
        std::fs::remove_file(&path).unwrap();
        map.release();
        assert_eq!(&map[..], b"hello, map");
        let empty = std::fs::File::create(&path).unwrap();
        assert!(Map::of(&empty).unwrap().is_empty());
        std::fs::remove_file(&path).unwrap();
    }
}
