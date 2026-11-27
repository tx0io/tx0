mod common;

use common::example;

#[test]
fn except_shadowed() {
    example(
        "except-shadowed",
        r#"
def read(path):
    try:
        return open(path).read()
    except OSError:
        return None
    except FileNotFoundError:  # want "`FileNotFoundError` is already caught by the earlier clause for `OSError`"
        return ""
    except (ValueError, IOError):  # want "`IOError` is already caught by the earlier clause for `OSError`"
        return ""


def convert(text, Custom):
    try:
        return int(text)
    except ValueError:
        return 0
    except ValueError:  # want "`ValueError` is already caught by an earlier clause"
        return 1
    except Custom:
        return 2
    except LookupError:
        return 3
    except KeyError:  # want "`KeyError` is already caught by the earlier clause for `LookupError`"
        return 4
"#,
    );
}
