//! Replacing files so that a reader sees the old content or the new one, never a part of
//! either, and so that processes writing the same file at once do not get in each other's
//! way.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Replaces the content of `path` with `bytes`. The bytes go to a new file next to it, with
/// a name no other process or thread uses, which is then renamed over `path`. An existing
/// file keeps its permissions. With `durable`, the new content is on disk before the
/// rename, so a crash leaves the old content or the new one.
pub(crate) fn replace(path: &Path, bytes: &[u8], durable: bool) -> io::Result<()> {
    let temp = temp_name(path);
    let written = write_new(&temp, path, bytes, durable).and_then(|()| tx0_sys::fs::rename(&temp, path));
    if written.is_err() {
        remove_temp(&temp);
    }
    written
}

/// [`replace`], with the new content written by `write` as it goes, for content too large to
/// hold in memory. Nothing replaces `path` if `write` fails.
pub(crate) fn replace_with<T>(
    path: &Path,
    durable: bool,
    write: impl FnOnce(&mut fs::File) -> io::Result<T>,
) -> io::Result<T> {
    let temp = temp_name(path);
    let written = write_new_with(&temp, path, durable, write)
        .and_then(|value| tx0_sys::fs::rename(&temp, path).map(|()| value));
    if written.is_err() {
        remove_temp(&temp);
    }
    written
}

/// Removes the new file of a replacement that failed. It carries the permissions of the file
/// it was to replace; on Windows a read-only file cannot be deleted, and the rename over a
/// read-only file is refused, so the attribute is taken off first.
fn remove_temp(temp: &Path) {
    #[cfg(windows)]
    if let Ok(metadata) = fs::metadata(temp)
        && metadata.permissions().readonly()
    {
        let mut permissions = metadata.permissions();
        #[allow(clippy::permissions_set_readonly_false, reason = "Windows has one read-only attribute")]
        permissions.set_readonly(false);
        let _ = fs::set_permissions(temp, permissions);
    }
    let _ = fs::remove_file(temp);
}

fn write_new(temp: &Path, path: &Path, bytes: &[u8], durable: bool) -> io::Result<()> {
    write_new_with(temp, path, durable, |file| file.write_all(bytes))
}

fn write_new_with<T>(
    temp: &Path,
    path: &Path,
    durable: bool,
    write: impl FnOnce(&mut fs::File) -> io::Result<T>,
) -> io::Result<T> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(temp)?;
    // Held while it is written: a file left by a writer that is gone has no lock.
    crate::roots::lock_new(&file);
    if let Ok(metadata) = fs::metadata(path) {
        file.set_permissions(metadata.permissions())?;
    }
    let value = write(&mut file)?;
    if durable {
        file.sync_all()?;
    }
    Ok(value)
}

/// A name in the directory of `path` that starts with a dot, so tools that skip hidden
/// files skip it, and holds the process id and a counter, so it is unique.
fn temp_name(path: &Path) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let name = path.file_name().map_or_else(|| "file".into(), |n| n.to_string_lossy().into_owned());
    path.with_file_name(format!(".{name}.{}.{n}.tx0-new", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_replaced_file_keeps_its_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tx0_testkit::TempDir::new();
        let path = dir.path().join("run.sh");
        fs::write(&path, "old").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o751)).unwrap();
        replace(&path, b"new", true).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o751);
    }

    #[test]
    fn indexes_saved_at_once_all_succeed_and_leave_no_temporary_files() {
        let dir = tx0_testkit::TempDir::new();
        let state = crate::State {
            index: dir.path().join("index"),
            last: dir.path().join("last"),
            probe: dir.path().join("clock"),
        };
        let index = tx0_index::Index::default();
        let saved = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    for _ in 0..50 {
                        state.save(&index).expect("every save succeeds");
                        replace(&state.last, b"last", false).expect("every replacement succeeds");
                        assert!(fs::metadata(&state.index).is_ok());
                        saved.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
        });
        assert_eq!(saved.load(Ordering::Relaxed), 400);
        assert_eq!(fs::read(&state.index).unwrap(), index.encode());
        let mut names: Vec<_> = fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        names.sort();
        assert_eq!(names, ["index", "last"]);
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn paths_with_spaces_and_unicode_are_replaced_and_created() {
        let dir = tx0_testkit::TempDir::new();
        let sub = dir.path().join("mit Leerzeichen und Ümlauten ✓");
        fs::create_dir_all(&sub).unwrap();
        let path = sub.join("ファイル name.go");
        replace(&path, b"first", true).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"first");
        replace(&path, b"second", false).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second");
        assert_eq!(names(&sub), ["ファイル name.go"]);
    }

    #[test]
    fn a_failed_write_leaves_the_old_content_and_no_temporary_file() {
        let dir = tx0_testkit::TempDir::new();
        let path = dir.path().join("a.go");
        fs::write(&path, "old").unwrap();
        let result = replace_with(&path, true, |file| {
            file.write_all(b"half")?;
            Err::<(), _>(io::Error::other("the writer gave up"))
        });
        assert_eq!(result.unwrap_err().to_string(), "the writer gave up");
        assert_eq!(fs::read_to_string(&path).unwrap(), "old");
        assert_eq!(names(dir.path()), ["a.go"]);
        assert_eq!(replace_with(&path, false, |file| file.write_all(b"new").map(|()| 7)).unwrap(), 7);
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
    }

    #[test]
    fn a_missing_directory_fails_without_creating_anything() {
        let dir = tx0_testkit::TempDir::new();
        let path = dir.path().join("missing/a.go");
        assert_eq!(replace(&path, b"x", true).unwrap_err().kind(), io::ErrorKind::NotFound);
        assert!(names(dir.path()).is_empty());
    }

    /// A read-only file is replaced with the new content and stays read-only, or, where the
    /// system refuses to replace it, is left as it was; either way nothing else is left.
    #[test]
    fn a_read_only_file_is_replaced_whole_or_not_at_all() {
        let dir = tx0_testkit::TempDir::new();
        let path = dir.path().join("locked.go");
        fs::write(&path, "old").unwrap();
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions).unwrap();
        let result = replace(&path, b"new", true);
        let content = fs::read_to_string(&path).unwrap();
        let read_only = fs::metadata(&path).unwrap().permissions().readonly();
        assert_eq!(names(dir.path()), ["locked.go"], "{result:?}");
        match result {
            Ok(()) => assert_eq!((content.as_str(), read_only), ("new", true)),
            Err(_) => assert_eq!(content, "old"),
        }
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        fs::set_permissions(&path, permissions).unwrap();
    }

    /// A reader that has the file open keeps reading the old content to its end, and the
    /// replacement is complete for the next reader. On Windows the open handle may refuse the
    /// rename; then the old content stays.
    #[test]
    fn a_reader_with_the_file_open_sees_old_or_new_content_whole() {
        use std::io::Read;
        let dir = tx0_testkit::TempDir::new();
        let path = dir.path().join("index");
        let old = vec![b'o'; 100_000];
        fs::write(&path, &old).unwrap();
        let mut reader = fs::File::open(&path).unwrap();
        let mut start = [0; 10];
        reader.read_exact(&mut start).unwrap();
        let new = vec![b'n'; 50_000];
        let result = replace(&path, &new, false);
        let mut rest = Vec::new();
        reader.read_to_end(&mut rest).unwrap();
        assert_eq!(rest.len() + 10, old.len(), "the open file is the old one");
        assert!(rest.iter().all(|&b| b == b'o'));
        let now = fs::read(&path).unwrap();
        match result {
            Ok(()) => assert_eq!(now, new),
            Err(_) => assert_eq!(now, old),
        }
        drop(reader);
        assert_eq!(names(dir.path()), ["index"]);
    }
}
