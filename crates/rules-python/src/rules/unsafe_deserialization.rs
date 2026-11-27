use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::calls_named;

/// `pickle.loads(data)`: unpickling can call any function the data names, so reading a
/// pickle is running code. Data from a network, an upload or any place others can write
/// to can take over the program (CWE-502). The same holds for `marshal`, `shelve`,
/// `dill`, `jsonpickle`, `joblib.load` and `pandas.read_pickle`, which are built on the
/// same mechanism. JSON or another format without code is safe to read.
pub(crate) struct UnsafeDeserialization(RuleInfo);

impl UnsafeDeserialization {
    pub(crate) fn new() -> Self {
        Self(info(
            "unsafe-deserialization",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-502"],
            "data is read with `pickle` or a format that can run code",
        ))
    }
}

impl Default for UnsafeDeserialization {
    fn default() -> Self {
        Self::new()
    }
}

const READERS: &[&str] = &[
    "pickle.load",
    "pickle.loads",
    "pickle.Unpickler",
    "cPickle.load",
    "cPickle.loads",
    "cPickle.Unpickler",
    "_pickle.load",
    "_pickle.loads",
    "dill.load",
    "dill.loads",
    "marshal.load",
    "marshal.loads",
    "shelve.open",
    "jsonpickle.decode",
    "joblib.load",
    "pandas.read_pickle",
];

impl Rule for UnsafeDeserialization {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, READERS) {
            cx.report(call, format!("`{name}` can run code that the data names"))
                .note("only read such data from a source that no one else can write to")
                .emit();
        }
    }
}
