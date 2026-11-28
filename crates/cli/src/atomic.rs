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
    let written = write_new(&temp, path, bytes, durable).and_then(|()| fs::rename(&temp, path));
    if written.is_err() {
        let _ = fs::remove_file(&temp);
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
    let written =
        write_new_with(&temp, path, durable, write).and_then(|value| fs::rename(&temp, path).map(|()| value));
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written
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
}
