//! Canonical paths in the form that people and other programs use.
//!
//! On Windows, [`std::fs::canonicalize`] returns verbatim paths (`\\?\C:\work\tree`). The
//! standard library joins and opens those correctly, but everything else trips over them:
//! they show up in messages, a path that an editor or agent passes in (`C:\work\tree\a.go`)
//! is not below such a root for [`Path::strip_prefix`], and programs started there (git,
//! `cmd.exe`) may refuse the prefix. The ordinary form works for all of them, and the
//! standard library still turns it into a verbatim path by itself where a path is too long.

use std::io;
use std::path::{Path, PathBuf};

/// The absolute path of `path` with symbolic links resolved, in the ordinary form where it
/// has one.
///
/// # Errors
///
/// If the path does not exist or cannot be resolved.
pub fn canonicalize(path: &Path) -> io::Result<PathBuf> {
    let canonical = std::fs::canonicalize(path)?;
    Ok(ordinary(&canonical.to_string_lossy()).map_or(canonical, PathBuf::from))
}

/// The ordinary form of a verbatim path, if it denotes the same file: `\\?\C:\a` becomes
/// `C:\a` and `\\?\UNC\server\share\a` becomes `\\server\share\a`, unless a component would
/// mean something else without the prefix (device names such as `NUL`, trailing dots or
/// spaces, which the system strips) or the path holds characters that only verbatim paths
/// allow.
fn ordinary(path: &str) -> Option<String> {
    let rest = path.strip_prefix(r"\\?\")?;
    let (prefix, components) = if let Some(unc) = rest.strip_prefix(r"UNC\") {
        (r"\\", unc)
    } else {
        let bytes = rest.as_bytes();
        if bytes.len() < 3 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' || bytes[2] != b'\\' {
            return None;
        }
        ("", rest)
    };
    let plain = components.split('\\').skip(usize::from(prefix.is_empty())).all(|component| {
        !component.ends_with(['.', ' '])
            && !component.contains(['/', '<', '>', ':', '"', '|', '?', '*'])
            && !component.chars().any(char::is_control)
            && !is_device(component)
    });
    plain.then(|| format!("{prefix}{components}"))
}

/// Whether Windows treats the name as a device in every directory: `CON`, `PRN`, `AUX`,
/// `NUL`, `COM1` to `COM9` and `LPT1` to `LPT9`, also with an extension or superscript digit.
fn is_device(component: &str) -> bool {
    let stem = component.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    match stem.as_str() {
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" => true,
        _ => {
            let (name, digit) = stem.split_at(stem.len().min(3));
            matches!(name, "COM" | "LPT")
                && matches!(digit, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ordinary;

    #[test]
    fn verbatim_paths_become_ordinary_where_that_means_the_same() {
        assert_eq!(ordinary(r"\\?\C:\work\tree").as_deref(), Some(r"C:\work\tree"));
        assert_eq!(ordinary(r"\\?\C:\").as_deref(), Some(r"C:\"));
        assert_eq!(ordinary(r"\\?\UNC\server\share\a").as_deref(), Some(r"\\server\share\a"));
        assert_eq!(ordinary(r"C:\already"), None);
        assert_eq!(ordinary("/home/user"), None);
        assert_eq!(ordinary(r"\\?\Volume{1234}\a"), None);
        assert_eq!(ordinary(r"\\?\C:\a\NUL"), None);
        assert_eq!(ordinary(r"\\?\C:\a\com1.txt"), None);
        assert_eq!(ordinary(r"\\?\C:\a\LPT²"), None);
        assert_eq!(ordinary(r"\\?\C:\a\trailing."), None);
        assert_eq!(ordinary(r"\\?\C:\a\b c "), None);
        assert_eq!(ordinary(r"\\?\C:\a\what?"), None);
        assert_eq!(
            ordinary(r"\\?\C:\a\console\com10\nul-ish").as_deref(),
            Some(r"C:\a\console\com10\nul-ish")
        );
    }

    #[test]
    fn existing_paths_resolve_and_missing_ones_fail() {
        let dir = tx0_testkit::TempDir::new();
        let canonical = super::canonicalize(dir.path()).unwrap();
        assert!(canonical.is_absolute());
        assert!(!canonical.to_string_lossy().starts_with(r"\\?\"));
        assert!(canonical.join("a/b").starts_with(&canonical));
        assert!(super::canonicalize(&dir.path().join("missing")).is_err());
    }
}
