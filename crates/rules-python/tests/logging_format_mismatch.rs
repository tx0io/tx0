mod common;

use common::example;

#[test]
fn logging_format_mismatch() {
    example(
        "logging-format-mismatch",
        r#"
import logging

logger = logging.getLogger(__name__)
audit = logging.getLogger("audit")


def move(src, dst, writer):
    logger.info("moved %s to %s", src)  # want "the message has 2 conversions, but 1 values are given, so logging prints an error instead of this line"
    audit.warning("copied %s", src, dst)  # want "the message has 1 conversions, but 2 values are given"
    logging.error("%(a)s and %(b)s", src, dst)  # want "the message names its values, so it needs one mapping"
    logger.log(logging.INFO, "%d%%", src)
    logger.info("moved %s to %s", src, dst)
    logger.info("100% done")
    writer.info("%s %s", src)
"#,
    );
}
