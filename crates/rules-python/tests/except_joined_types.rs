mod common;

use common::example;

#[test]
fn except_joined_types() {
    example(
        "except-joined-types",
        r#"
def parse(text):
    try:
        return int(text)
    except ValueError or TypeError:  # want "`ValueError or TypeError` is one exception type, the first of them"
        return None
    except (KeyError and IndexError):  # want "the last of them"
        return None
    except (OSError, EOFError):
        return None
"#,
    );
}
