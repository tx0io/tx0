use crate::common::example;

#[test]
fn derive_with_manual_counterpart() {
    example(
        "derive-with-manual-counterpart",
        r#"
#[derive(Hash, Eq)]
struct Key { // want "`Key` derives `Hash` but implements `PartialEq` by hand"
    id: u32,
    label: String,
}

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

#[derive(Hash, PartialEq, Eq)]
struct Plain(u32);

#[derive(Hash, PartialEq, Eq)]
struct Name(String);

impl PartialEq<str> for Name {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

#[derive(Hash, PartialEq, Eq)]
struct Name(String);

impl PartialEq<str> for Name {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}
"#,
    );
}
