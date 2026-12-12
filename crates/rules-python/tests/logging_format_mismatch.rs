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

#[test]
fn logging_format_mismatch_leaves_brace_loggers_alone() {
    example(
        "logging-format-mismatch",
        r#"
import logging
import structlog
from loguru import logger as log2
from app.core import logger

slog = structlog.get_logger()
std = logging.getLogger(__name__)


def run(job_id, err):
    logger.warning("job {} failed: {}", job_id, err)
    log2.info("job {} done", job_id)
    log2.info("%s and %s", job_id)
    slog.info("job %s", job_id, err)
    std.info("job {} failed", job_id)  # want "the message has 0 conversions, but 1 values are given"
    logger.info("job %s failed: %s", job_id)  # want "the message has 2 conversions, but 1 values are given"
"#,
    );
}
