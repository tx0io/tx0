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

#[test]
fn thread_never_joined() {
    example(
        "thread-never-joined",
        r#"
#include <thread>

void work();

void start() {
  std::thread worker(work); // want "the thread `worker` is never joined or detached"
  std::thread joined(work);
  joined.join();
  std::thread detached(work);
  detached.detach();
}
"#,
    );
}

#[test]
fn condition_wait_without_predicate() {
    example(
        "condition-wait-without-predicate",
        r#"
#include <condition_variable>
#include <mutex>

std::mutex m;
std::condition_variable cv;
bool ready = false;

void consume() {
  std::unique_lock<std::mutex> lock(m);
  cv.wait(lock); // want "`cv.wait` has no predicate and is not in a loop"
  cv.wait(lock, [] { return ready; });
  while (!ready)
    cv.wait(lock);
}
"#,
    );
}

#[test]
fn atomic_read_modify_write_split() {
    example(
        "atomic-read-modify-write-split",
        r#"
#include <atomic>

std::atomic<int> hits{0};

void count(int n) {
  hits = hits + n; // want "`hits` is read and written in two atomic steps"
  hits += n;
  hits = 0;
}
"#,
    );
}
