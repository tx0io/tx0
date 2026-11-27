//! Read-only memory maps of files, for measuring them against reading.
//!
//! A map shares the page cache instead of copying the file, but a file that another process
//! truncates while it is mapped makes the next access to the missing pages fail with SIGBUS.
//! The work tree is edited while tx0 runs (editors, agents, `git checkout`), so a map is only
//! safe for files tx0 owns, such as its own cache segments.

use std::fs::File;
use std::io;
use std::ops::Deref;
use std::os::fd::AsRawFd;

/// A file mapped read-only and privately into memory.
#[derive(Debug)]
pub struct Map {
    ptr: *mut u8,
    len: usize,
}

// SAFETY: the mapping is read-only and owned by this value; sharing `&[u8]` across threads is
// what a slice allows.
unsafe impl Send for Map {}
// SAFETY: as above, nothing writes through the pointer.
unsafe impl Sync for Map {}

const PROT_READ: i32 = 1;
const MAP_PRIVATE: i32 = 2;

unsafe extern "C" {
    fn mmap(
        addr: *mut std::ffi::c_void,
        len: usize,
        prot: i32,
        flags: i32,
        fd: i32,
        offset: i64,
    ) -> *mut std::ffi::c_void;
    fn munmap(addr: *mut std::ffi::c_void, len: usize) -> i32;
}

impl Map {
    /// Maps the first `len` bytes of `file`, which should be its length. An empty file gives an
    /// empty map without calling the system.
    ///
    /// # Errors
    ///
    /// When the system refuses the map, for example for a pipe or a directory.
    pub fn new(file: &File, len: usize) -> io::Result<Self> {
        if len == 0 {
            return Ok(Self { ptr: std::ptr::NonNull::dangling().as_ptr(), len: 0 });
        }
        // SAFETY: a fresh private read-only mapping of an open descriptor; the kernel picks the
        // address, and the result is checked before use.
        let ptr = unsafe { mmap(std::ptr::null_mut(), len, PROT_READ, MAP_PRIVATE, file.as_raw_fd(), 0) }
            .cast::<u8>();
        if ptr as isize == -1 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self { ptr, len })
    }
}

impl Deref for Map {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        // SAFETY: `ptr` is a live mapping of `len` readable bytes (or dangling with length 0)
        // until `drop`; see the module documentation for files truncated meanwhile.
        unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
    }
}

impl Drop for Map {
    fn drop(&mut self) {
        if self.len > 0 {
            // SAFETY: unmaps exactly the mapping this value created, once.
            unsafe { munmap(self.ptr.cast(), self.len) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_the_content_of_a_file() {
        let dir = tx0_testkit::TempDir::new();
        let path = dir.path().join("a.txt");
        std::fs::write(&path, b"hello map").unwrap();
        let file = File::open(&path).unwrap();
        let map = Map::new(&file, 9).unwrap();
        assert_eq!(&*map, b"hello map");
        let empty = Map::new(&file, 0).unwrap();
        assert!(empty.is_empty());
    }
}
