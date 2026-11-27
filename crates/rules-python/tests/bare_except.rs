mod common;

use common::example;

#[test]
fn bare_except() {
    example(
        "bare-except",
        r#"
def load(path, log):
    try:
        return open(path).read()
    except:  # want "`except:` also catches `KeyboardInterrupt` and `SystemExit`"
        return None


def cleanup(path, log):
    try:
        return open(path).read()
    except:
        log("failed")
        raise


def run(code, log):
    try:
        exec(code)
    except SystemExit:
        raise
    except:
        log("error")


def typed(path, log):
    try:
        return open(path).read()
    except OSError:
        return None
    except Exception as error:
        log(error)
"#,
    );
}
