//! One file per object, for stores that are plain directories.
//!
//! An object is named by the fingerprint of its bytes and never changes. Writers create a
//! temporary file and rename it into place, so readers never see a partial object and
//! concurrent writers of the same object need no lock. Every read is checked against the
//! name, so a damaged object is reported, never returned.
//!
//! Layout: `<root>/objects/<first two hex digits>/<remaining 62>` and `<root>/tmp/`.

use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use tx0_fingerprint::Fingerprint;

const DOMAIN: &str = "tx0 store object v1";

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug)]
pub struct Store {
    objects: PathBuf,
    temp: PathBuf,
}

impl Store {
    /// Opens a store, creating its directories if needed.
    ///
    /// # Errors
    ///
    /// If the directories cannot be created.
    pub fn open(root: &Path) -> io::Result<Self> {
        let objects = root.join("objects");
        let temp = root.join("tmp");
        fs::create_dir_all(&objects)?;
        fs::create_dir_all(&temp)?;
        Ok(Self { objects, temp })
    }

    /// The name an object with these bytes has.
    #[must_use]
    pub fn name_of(bytes: &[u8]) -> Fingerprint {
        Fingerprint::of_bytes(DOMAIN, bytes)
    }

    /// Stores bytes and returns their name. Storing an existing object does nothing.
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn put(&self, bytes: &[u8]) -> io::Result<Fingerprint> {
        let name = Self::name_of(bytes);
        let path = self.path(name);
        if path.exists() {
            return Ok(name);
        }
        if let Some(shard) = path.parent() {
            fs::create_dir_all(shard)?;
        }
        let temp = self.temp.join(format!("{}-{}", process::id(), NEXT_TEMP.fetch_add(1, Ordering::Relaxed)));
        let written = fs::File::create_new(&temp).and_then(|mut file| file.write_all(bytes));
        let placed = written.and_then(|()| fs::rename(&temp, &path));
        if let Err(error) = placed {
            let _ = fs::remove_file(&temp);
            // Another writer may have placed the same object first.
            if !path.exists() {
                return Err(error);
            }
        }
        Ok(name)
    }

    /// Reads an object. Returns `None` if it is not in the store.
    ///
    /// # Errors
    ///
    /// On file system errors, and with [`ErrorKind::InvalidData`] if the stored bytes do not
    /// match the name.
    pub fn get(&self, name: Fingerprint) -> io::Result<Option<Vec<u8>>> {
        match fs::read(self.path(name)) {
            Ok(bytes) if Self::name_of(&bytes) == name => Ok(Some(bytes)),
            Ok(_) => Err(io::Error::new(ErrorKind::InvalidData, format!("object {name} is damaged"))),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    #[must_use]
    pub fn contains(&self, name: Fingerprint) -> bool {
        self.path(name).exists()
    }

    fn path(&self, name: Fingerprint) -> PathBuf {
        let hex = name.to_hex();
        self.objects.join(&hex[..2]).join(&hex[2..])
    }
}
