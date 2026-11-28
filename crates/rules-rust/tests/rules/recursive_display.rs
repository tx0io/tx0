use crate::common::example;

#[test]
fn recursive_display() {
    example(
        "recursive-display",
        r#"
use std::fmt;

struct Name(String);

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self) // want "recurses forever"
    }
}

impl fmt::Debug for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = self.to_string();
        write!(f, "{:?}", self.0)
    }
}

struct Id(u32);

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = self.to_string(); // want "recurses forever"
        f.write_str(&s)
    }
}
"#,
    );
}
