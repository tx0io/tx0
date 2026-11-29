//! Which files of a project count: what is left out as vendored or built, and what counts
//! as test code.

/// Paths left out of every project, as `exclude` globs of `tx0.toml`: code copied from
/// other projects and the output of builds, which their authors do not edit. Generated
/// files that say so are left out by the language packs themselves.
pub(crate) const EXCLUDE: [&str; 13] = [
    "vendor",
    "third_party",
    "third-party",
    "thirdparty",
    "3rdparty",
    "3rd_party",
    "node_modules",
    "bower_components",
    "dist",
    "*.min.js",
    "*.bundle.js",
    "*.min.css",
    "*-min.js",
];

/// Whether a path, relative to its project, is left out by [`EXCLUDE`].
pub(crate) fn excluded(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let dirs = &path[..path.len() - name.len()];
    let directory = |d: &str| dirs.split('/').any(|part| part == d);
    EXCLUDE.iter().any(|glob| match glob.strip_prefix('*') {
        Some(suffix) => name.ends_with(suffix),
        None => directory(glob),
    })
}

/// Directories whose code is tests, fixtures or test data.
const TEST_DIRS: [&str; 25] = [
    "test",
    "testcode",
    "testsuite",
    "testdir",
    "regress",
    "selftests",
    "unittest",
    "unittests",
    "@tests",
    "test_cases",
    "tests",
    "testing",
    "testdata",
    "test-data",
    "test_data",
    "testcases",
    "__tests__",
    "__mocks__",
    "spec",
    "specs",
    "e2e",
    "fixtures",
    "fixture",
    "integration-tests",
    "androidTest",
];

/// Whether a path, relative to its project, is test code: in a test directory, or named
/// as a test by the conventions of its language.
pub(crate) fn is_test(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let dirs = &path[..path.len() - name.len()];
    if dirs
        .split('/')
        .any(|part| {
            TEST_DIRS.contains(&part)
                || part.ends_with("-tests")
                || part.ends_with("_test")
                || part.strip_suffix("test").is_some_and(|stem| stem.ends_with('.'))
                || part.starts_with("fixtures")
                || part == "testFixtures"
                // Gradle source sets such as `internalClusterTest` and `javaRestTest`.
                || (part.len() > 4 && part.ends_with("Test") && part.starts_with(|c: char| c.is_ascii_lowercase()))
        })
    {
        return true;
    }
    let stem = name.split('.').next().unwrap_or(name);
    let extension = name.rsplit('.').next().unwrap_or("");
    stem.ends_with("_test")
        || stem.ends_with("_tests")
        || stem.ends_with("_spec")
        || stem.ends_with("-test")
        || stem.ends_with("-tests")
        || stem.starts_with("test_")
        || name == "conftest.py"
        || name.contains(".test.")
        || name.contains(".spec.")
        || name.contains(".test-d.")
        || (matches!(extension, "java" | "kt" | "cs" | "scala" | "swift" | "php")
            && (stem.ends_with("Test")
                || stem.ends_with("Tests")
                || stem.ends_with("Spec")
                || stem.ends_with("IT")))
}

#[cfg(test)]
mod tests {
    use super::{excluded, is_test};

    #[test]
    fn test_code_is_recognised_by_directory_and_name() {
        for path in [
            "pkg/foo_test.go",
            "src/test/java/a/FooTest.java",
            "tests/test_x.py",
            "lib/x.spec.ts",
            "a/__tests__/b.js",
            "x/testdata/bad.go",
            "spec/models/user_spec.rb",
            "Lib/test/test_os.py",
            "stubs/openpyxl/@tests/test_cases/check_x.py",
            "src/testRunner/unittests/sys/watch.ts",
            "src/v5.0.0/theme-spacing.test/actual.js",
            "external/builder/fixtures_babel/deadcode.js",
            "packages/static-html-tools/html-scanner-tests.js",
            "packages/meteor/meteor.native.test-d.ts",
            "x-pack/plugin/esql/src/internalClusterTest/java/A.java",
            "junit-jupiter-api/src/testFixtures/java/B.java",
            "gcc/testsuite/gcc.dg/pr54669.c",
            "runtime/syntax/testdir/input/java_annotations.java",
        ] {
            assert!(is_test(path), "{path}");
        }
        for path in ["src/main.go", "lib/contest.py", "src/Testing.java", "latest/x.py", "src/protest.c"] {
            assert!(!is_test(path), "{path}");
        }
    }

    #[test]
    fn vendored_and_built_files_are_left_out() {
        assert!(excluded("vendor/github.com/x/y.go"));
        assert!(excluded("web/node_modules/a/index.js"));
        assert!(excluded("static/jquery.min.js"));
        assert!(!excluded("src/vendors.go"));
        assert!(!excluded("distance/x.py"));
    }
}
