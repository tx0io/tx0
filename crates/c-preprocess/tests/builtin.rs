//! The built-in compiler headers, with no directory of the file system to search.

mod support;

use std::sync::Arc;

use support::profile;
use tx0_c_preprocess::builtin::{BUILTIN_INCLUDE, BUNDLES, HEADERS, MUSL_INCLUDE, files, header};
use tx0_c_preprocess::{Config, Session, Severity, Std};

/// A configuration whose only system directory is the one of the built-in headers.
fn config(std: &str) -> Config {
    let mut profile = (*profile()).clone();
    profile.system_dirs = vec![BUILTIN_INCLUDE.into()];
    profile.quote_dirs.clear();
    let mut config = Config::new(Arc::new(profile));
    config.std = Std::parse(std).expect("a standard");
    config
}

fn run(std: &str, source: &str) -> String {
    let mut session = Session::new();
    session.add_file("/t/main.c", source);
    let unit = session.preprocess(&config(std), "/t/main.c".as_ref());
    let errors: Vec<_> = unit.diagnostics.iter().filter(|d| d.severity >= Severity::Error).collect();
    assert!(errors.is_empty(), "{errors:?}");
    unit.text(&session)
}

#[test]
fn every_header_preprocesses_alone_in_every_standard() {
    for std in ["c89", "c99", "gnu11", "c17", "gnu17", "c23", "gnu23"] {
        for (name, _) in HEADERS {
            let source = format!("#include <{name}>\n#include <{name}>\n");
            run(std, &source);
        }
    }
}

#[test]
fn a_unit_without_system_directories_gets_the_compiler_headers() {
    let source = "\
#include <stddef.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <limits.h>
#include <float.h>
#include <stdalign.h>
#include <stdnoreturn.h>
#include <iso646.h>
size_t s = SIZE_MAX;
int i = INT_MAX, j = CHAR_BIT;
long m = LONG_MIN;
uint32_t u = UINT32_C(7);
bool b = true;
int d = FLT_MANT_DIG;
alignas(8) char c;
noreturn void stop(void);
int o = offsetof(struct pair, second);
int x = 1 and 2;
void f(int n, ...) { va_list ap; va_start(ap, n); va_end(ap); }
";
    let text = run("gnu17", source);
    for expected in [
        "typedef long unsigned int size_t ;",
        "typedef unsigned int uint32_t ;",
        "size_t s = 0xffffffffffffffffUL ;",
        "int i = 0x7fffffff , j = 8 ;",
        "long m = ( - 0x7fffffffffffffffL - 1L ) ;",
        "uint32_t u = 7U ;",
        "_Bool b = 1 ;",
        "int d = 24 ;",
        "_Alignas ( 8 ) char c ;",
        "_Noreturn void stop ( void ) ;",
        "__builtin_offsetof ( struct pair , second )",
        "int x = 1 && 2 ;",
        "__builtin_va_start ( ap , n )",
    ] {
        assert!(text.contains(expected), "`{expected}` is missing in:\n{text}");
    }
}

#[test]
fn a_c_library_can_ask_for_single_names() {
    let text = run("gnu17", "#define __need_size_t\n#include <stddef.h>\n#ifdef offsetof\nall\n#endif\n");
    assert!(text.contains("size_t"), "{text}");
    assert!(!text.contains("ptrdiff_t") && !text.contains("all"), "{text}");
    let text = run("gnu17", "#define __need___va_list\n#include <stdarg.h>\n#ifdef va_arg\nall\n#endif\n");
    assert_eq!(text, "typedef __builtin_va_list __gnuc_va_list ;");
}

#[test]
fn limits_and_stdint_hand_over_to_the_c_library() {
    let mut session = Session::new();
    session.add_file("/t/main.c", "#include <limits.h>\n#include <stdint.h>\nint p = PATH_MAX;\n");
    session.add_file(
        "/libc/limits.h",
        "#ifndef _GCC_LIMITS_H_\n#error compiler part\n#endif\n#define PATH_MAX 4096\n",
    );
    session.add_file("/libc/stdint.h", "typedef int libc_int;\n");
    let mut config = config("gnu17");
    let mut profile = (*config.profile).clone();
    profile.system_dirs.push("/libc".into());
    config.profile = Arc::new(profile);
    let unit = session.preprocess(&config, "/t/main.c".as_ref());
    assert!(unit.diagnostics.iter().all(|d| d.severity < Severity::Error), "{:?}", unit.diagnostics);
    let text = unit.text(&session);
    assert!(text.contains("typedef int libc_int ;") && !text.contains("int8_t"), "{text}");
    assert!(text.contains("int p = 4096 ;"), "{text}");
}

#[test]
fn the_directory_is_never_read_from_the_file_system() {
    let mut session = Session::new();
    session.add_file("/t/main.c", "#if __has_include(<immintrin.h>)\nfound\n#endif\n");
    let unit = session.preprocess(&config("gnu17"), "/t/main.c".as_ref());
    assert_eq!(unit.text(&session), "");
}

/// Headers of the C library that most programs include, from C17 and POSIX.
const LIBRARY_HEADERS: &[&str] = &[
    "assert.h",
    "complex.h",
    "ctype.h",
    "errno.h",
    "fenv.h",
    "float.h",
    "inttypes.h",
    "iso646.h",
    "limits.h",
    "locale.h",
    "math.h",
    "setjmp.h",
    "signal.h",
    "stdalign.h",
    "stdarg.h",
    "stdatomic.h",
    "stdbool.h",
    "stddef.h",
    "stdint.h",
    "stdio.h",
    "stdlib.h",
    "stdnoreturn.h",
    "string.h",
    "tgmath.h",
    "threads.h",
    "time.h",
    "uchar.h",
    "wchar.h",
    "wctype.h",
    "pthread.h",
    "unistd.h",
    "fcntl.h",
    "dirent.h",
    "sys/types.h",
    "sys/stat.h",
    "sys/socket.h",
    "netinet/in.h",
    "arpa/inet.h",
    "netdb.h",
    "poll.h",
    "sys/mman.h",
    "sys/time.h",
    "sys/wait.h",
    "dlfcn.h",
    "strings.h",
    "termios.h",
];

/// Preprocesses a unit that includes `headers` with the given system directories after the
/// built-in one, and checks that it has no errors and that macros of the library expand.
fn library_unit(dirs: &[&str], headers: &[&str]) {
    let mut config = config("gnu17");
    let mut profile = (*config.profile).clone();
    profile.system_dirs.extend(dirs.iter().map(Into::into));
    config.profile = Arc::new(profile);
    let source: String = headers.iter().flat_map(|h| ["#include <", h, ">\n"]).collect();
    let mut session = Session::new();
    session.add_file(
        "/t/main.c",
        format!("{source}size_t n = SIZE_MAX; int p = PATH_MAX; FILE *f; int e = EOF;\n"),
    );
    let unit = session.preprocess(&config, "/t/main.c".as_ref());
    let errors: Vec<_> = unit.diagnostics.iter().filter(|d| d.severity >= Severity::Error).collect();
    assert!(errors.is_empty(), "{errors:?}");
    let text = unit.text(&session);
    let tail = text.rsplit_once("size_t n =").map_or("", |(_, t)| t);
    assert!(!tail.is_empty() && !["SIZE_MAX", "PATH_MAX", "EOF"].iter().any(|m| tail.contains(m)), "{tail}");
}

/// The headers of the C library on this machine, if it has any where Linux keeps them,
/// work with the built-in compiler headers and without GCC's.
#[test]
fn the_system_c_library_works_with_the_built_in_headers() {
    if !std::path::Path::new("/usr/include/stdlib.h").is_file() {
        return;
    }
    let dirs = ["/usr/local/include", "/usr/include/x86_64-linux-gnu", "/usr/include"];
    let present: Vec<&str> = LIBRARY_HEADERS
        .iter()
        .copied()
        .filter(|h| {
            dirs.iter().any(|d| std::path::Path::new(d).join(h).is_file())
                || HEADERS.iter().any(|(n, _)| n == h)
        })
        .collect();
    library_unit(&dirs, &present);
}

#[test]
fn the_bundled_c_library_needs_nothing_from_the_machine() {
    library_unit(&[MUSL_INCLUDE], LIBRARY_HEADERS);
}

#[test]
fn every_bundled_file_unpacks() {
    for bundle in BUNDLES {
        let names = files(bundle);
        assert!(names.len() > 100, "{}: {} files", bundle.name, names.len());
        for name in names {
            let path = std::path::Path::new(bundle.dir).join(name);
            assert!(header(&path).is_some(), "{}", path.display());
        }
    }
    assert!(header("<tx0>/musl/nope.h".as_ref()).is_none());
    assert!(header("<tx0>/include/stddef.h".as_ref()).is_some());
}
