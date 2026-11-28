mod common;

use common::example;

#[test]
fn blocking_call_in_async() {
    example(
        "blocking-call-in-async",
        r#"
import subprocess
import time

import requests


async def work(url):
    time.sleep(1)  # want "`time.sleep` blocks the event loop, and every other task waits for it"
    subprocess.run(["ls"])  # want "`subprocess.run` blocks the event loop"
    requests.get(url, timeout=5)  # want "`requests.get` blocks the event loop"

    def inner():
        time.sleep(1)

    return inner


def sync():
    time.sleep(1)
"#,
    );
}
