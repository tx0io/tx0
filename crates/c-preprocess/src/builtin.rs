//! Headers that come with tx0, so that C can be preprocessed on a machine without a
//! compiler or a C library installed.
//!
//! - The compiler's own headers, in [`BUILTIN_INCLUDE`]: `stddef.h`, `stdarg.h`,
//!   `limits.h`, `stdatomic.h` and the others that C17 and C23 require of a freestanding
//!   implementation, which a C library's headers include from the compiler's directory.
//!   They are written for tx0 from the standard and take the types and values from the
//!   macros the [`Profile`](crate::Profile) predefines, so they fit any profile.
//!   `limits.h`, `stdint.h` and `stdbit.h` hand over to the C library's headers of the
//!   same name where there are any, as the compiler's do.
//! - The headers of musl, a C library under the MIT license, as it installs them for
//!   x86-64 Linux, in [`MUSL_INCLUDE`].
//! - The headers of LLVM's C++ standard library, libc++, under the Apache License 2.0 with
//!   LLVM exceptions, configured for Linux with musl, in [`LIBCXX_INCLUDE`].
//!
//! The libraries' headers come from their released sources through
//! `vendor/fetch.py`, which pins the versions and checksums and keeps their licenses
//! beside the packs. The packs are compressed into the binary and each file is
//! decompressed on first use, once per process. None of these directories is looked up on
//! the file system, and nothing is written anywhere: a configuration uses them by naming
//! the directories among its system directories. [`Bundle`] tells which ones there are.

use std::collections::BTreeMap;
use std::path::{Component, Path};
use std::sync::{Arc, OnceLock};

use crate::inflate::inflate;

/// The directory of the compiler's own headers. It is not a path of the file system: the
/// `<` keeps it and the other bundled directories apart from real ones.
pub const BUILTIN_INCLUDE: &str = "<tx0>/include";

/// The directory of musl's headers.
pub const MUSL_INCLUDE: &str = "<tx0>/musl";

/// The directory of libc++'s headers.
pub const LIBCXX_INCLUDE: &str = "<tx0>/c++/v1";

/// The compiler's own headers, by name.
pub static HEADERS: &[(&str, &str)] = &[
    ("float.h", include_str!("../headers/float.h")),
    ("iso646.h", include_str!("../headers/iso646.h")),
    ("limits.h", include_str!("../headers/limits.h")),
    ("stdalign.h", include_str!("../headers/stdalign.h")),
    ("stdarg.h", include_str!("../headers/stdarg.h")),
    ("stdatomic.h", include_str!("../headers/stdatomic.h")),
    ("stdbit.h", include_str!("../headers/stdbit.h")),
    ("stdbool.h", include_str!("../headers/stdbool.h")),
    ("stdckdint.h", include_str!("../headers/stdckdint.h")),
    ("stddef.h", include_str!("../headers/stddef.h")),
    ("stdint.h", include_str!("../headers/stdint.h")),
    ("stdnoreturn.h", include_str!("../headers/stdnoreturn.h")),
];

/// A library whose headers are bundled.
#[derive(Clone, Copy, Debug)]
pub struct Bundle {
    pub name: &'static str,
    pub version: &'static str,
    pub license: &'static str,
    /// The directory its headers are found in.
    pub dir: &'static str,
    data: &'static [u8],
}

/// The bundled libraries.
pub static BUNDLES: &[Bundle] = &[
    Bundle {
        name: "musl",
        version: "1.2.5",
        license: "MIT",
        dir: MUSL_INCLUDE,
        data: include_bytes!("../vendor/musl.pack"),
    },
    Bundle {
        name: "libc++",
        version: "21.1.0",
        license: "Apache-2.0 WITH LLVM-exception",
        dir: LIBCXX_INCLUDE,
        data: include_bytes!("../vendor/libcxx.pack"),
    },
];

/// A pack read: where each file's data lies, and the files decompressed so far.
struct Pack {
    /// By name: the file's number, where its data starts, its length packed and unpacked.
    entries: BTreeMap<String, (usize, usize, usize, usize)>,
    files: Vec<OnceLock<Option<Arc<[u8]>>>>,
}

impl Pack {
    /// Reads the index of a pack in the format `vendor/fetch.py` describes.
    fn read(data: &[u8]) -> Option<Self> {
        let rest = data.strip_prefix(b"TX0PACK1")?;
        let u16_at =
            |at: usize| Some(usize::from(u16::from_le_bytes(rest.get(at..at + 2)?.try_into().ok()?)));
        let u32_at =
            |at: usize| usize::try_from(u32::from_le_bytes(rest.get(at..at + 4)?.try_into().ok()?)).ok();
        let count = u32_at(0)?;
        let mut at = 4;
        let mut listed = Vec::with_capacity(count);
        for _ in 0..count {
            let len = u16_at(at)?;
            let name = std::str::from_utf8(rest.get(at + 2..at + 2 + len)?).ok()?.to_owned();
            at += 2 + len;
            listed.push((name, u32_at(at)?, u32_at(at + 4)?, u32_at(at + 8)?));
            at += 12;
        }
        let base = 8 + at;
        let files = (0..listed.len()).map(|_| OnceLock::new()).collect();
        let entries = listed
            .into_iter()
            .enumerate()
            .map(|(i, (name, offset, packed, size))| (name, (i, base + offset, packed, size)))
            .collect();
        Some(Self { entries, files })
    }

    fn file(&self, data: &[u8], name: &str) -> Option<Arc<[u8]>> {
        let &(i, start, packed, size) = self.entries.get(name)?;
        self.files[i]
            .get_or_init(|| {
                let text = inflate(data.get(start..start + packed)?, size)?;
                (text.len() == size).then(|| Arc::from(text))
            })
            .clone()
    }
}

fn packs() -> &'static [Option<Pack>] {
    static PACKS: OnceLock<Vec<Option<Pack>>> = OnceLock::new();
    PACKS.get_or_init(|| BUNDLES.iter().map(|b| Pack::read(b.data)).collect())
}

/// The names of the files of a bundled library, sorted.
#[must_use]
pub fn files(bundle: &Bundle) -> Vec<&'static str> {
    let Some(i) = BUNDLES.iter().position(|b| b.dir == bundle.dir) else { return Vec::new() };
    packs()[i].as_ref().map_or_else(Vec::new, |p| p.entries.keys().map(String::as_str).collect())
}

/// Whether a path is in one of the bundled directories, which are never looked up on the
/// file system.
pub(crate) fn is_builtin(path: &Path) -> bool {
    path.components().next().is_some_and(|c| c.as_os_str() == "<tx0>")
}

/// The text of a bundled header, by its path, such as `<tx0>/musl/stdio.h`.
pub fn header(path: &Path) -> Option<Arc<[u8]>> {
    let relative = |dir: &str| -> Option<String> {
        let rest = path.strip_prefix(dir).ok()?;
        let parts: Option<Vec<&str>> = rest
            .components()
            .map(|c| match c {
                Component::Normal(part) => part.to_str(),
                _ => None,
            })
            .collect();
        Some(parts?.join("/"))
    };
    if let Some(name) = relative(BUILTIN_INCLUDE) {
        static HEADER_TEXTS: OnceLock<Vec<Arc<[u8]>>> = OnceLock::new();
        let texts =
            HEADER_TEXTS.get_or_init(|| HEADERS.iter().map(|(_, t)| Arc::from(t.as_bytes())).collect());
        let i = HEADERS.iter().position(|(n, _)| *n == name)?;
        return Some(texts[i].clone());
    }
    for (bundle, pack) in BUNDLES.iter().zip(packs()) {
        if let Some(name) = relative(bundle.dir) {
            return pack.as_ref()?.file(bundle.data, &name);
        }
    }
    None
}
