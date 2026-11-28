//! The compiler's own headers, built in: `stddef.h`, `stdarg.h`, `limits.h` and the other
//! headers that C17 and C23 require of a freestanding implementation, which a C library's
//! headers include from the compiler's directory.
//!
//! They are written from the standard and take the types and values from the macros the
//! [`Profile`](crate::Profile) predefines, so they fit any profile. Every [`Session`]
//! holds them in memory under the directory [`BUILTIN_INCLUDE`], which is never looked up
//! on the file system; a configuration uses them by naming that directory among its system
//! directories, where GCC's own directory would stand. `limits.h` and `stdint.h` hand over
//! to the C library's headers of the same name where there are any, as the compiler's do.
//!
//! [`Session`]: crate::Session

use std::path::Path;

/// The directory the built-in headers are found in. It is not a path of the file system:
/// the `<` keeps it apart from real directories.
pub const BUILTIN_INCLUDE: &str = "<tx0>/include";

/// The built-in headers, by name.
pub const HEADERS: &[(&str, &str)] = &[
    ("float.h", include_str!("../headers/float.h")),
    ("iso646.h", include_str!("../headers/iso646.h")),
    ("limits.h", include_str!("../headers/limits.h")),
    ("stdalign.h", include_str!("../headers/stdalign.h")),
    ("stdarg.h", include_str!("../headers/stdarg.h")),
    ("stdbool.h", include_str!("../headers/stdbool.h")),
    ("stdckdint.h", include_str!("../headers/stdckdint.h")),
    ("stddef.h", include_str!("../headers/stddef.h")),
    ("stdint.h", include_str!("../headers/stdint.h")),
    ("stdnoreturn.h", include_str!("../headers/stdnoreturn.h")),
];

/// Whether a path is in the directory of the built-in headers.
pub(crate) fn is_builtin(path: &Path) -> bool {
    path.starts_with(BUILTIN_INCLUDE)
}
