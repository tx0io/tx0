mod common;

use common::example;

#[test]
fn star_handler_group_type() {
    example(
        "star-handler-group-type",
        r#"
def run(task):
    try:
        task()
    except* ExceptionGroup:  # want "`except*` cannot match `ExceptionGroup`, so this clause raises `TypeError`"
        pass
    except* (ValueError, BaseExceptionGroup):  # want "`except*` cannot match `BaseExceptionGroup`"
        pass
    except* OSError:
        pass
"#,
    );
}
