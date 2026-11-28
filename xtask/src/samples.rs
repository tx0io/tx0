//! The sample files that `cargo xtask bench` measures, shared with the `stages` binary.

/// The sample files, relative to the repository, and the label they are reported under.
pub(crate) const SAMPLES: &[(&str, &str)] = &[
    ("go", "crates/lang-go/tests/snapshots/real_server.go"),
    ("python", "crates/lang-python/tests/snapshots/real_module.py"),
    ("typescript", "crates/lang-ts/tests/snapshots/real_service.ts"),
    ("tsx", "crates/lang-ts/tests/snapshots/real_component.tsx"),
    ("java", "crates/lang-java/tests/snapshots/real_service.java"),
    ("c", "crates/lang-c/tests/snapshots/real_driver.c"),
];
