mod common;

use common::example;

#[test]
fn request_without_timeout() {
    example(
        "request-without-timeout",
        r#"
import requests


def fetch(url, options):
    a = requests.get(url)  # want "`requests.get` waits for the server without a time limit"
    b = requests.post(url, data={})  # want "`requests.post` waits"
    c = requests.get(url, timeout=10)
    d = requests.get(url, **options)
    e = requests.get(url, timeout=None)
    return a, b, c, d, e
"#,
    );
}
