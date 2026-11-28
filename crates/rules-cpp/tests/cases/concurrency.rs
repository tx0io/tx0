//! concurrency

use super::common;

use common::example;

#[test]
fn async_result_discarded() {
    example(
        "async-result-discarded",
        r#"
#include <future>

void work();

void start() {
  std::async(std::launch::async, work); // want "the future of `std::async` is dropped"
  auto pending = std::async(std::launch::async, work);
  pending.wait();
}
"#,
    );
}
