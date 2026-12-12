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

#[test]
fn manual_mutex_locking() {
    example(
        "manual-mutex-locking",
        r#"
#include <mutex>

std::mutex m;
int value;

void set(int v) {
  m.lock(); // want "`m` is locked and unlocked by hand"
  value = v;
  m.unlock();
}

void get(int &out) {
  std::lock_guard<std::mutex> guard(m);
  out = value;
}

void wait_for(std::condition_variable &cv, bool &ready) {
  std::unique_lock<std::mutex> lk(m);
  lk.unlock();
  cv.notify_one();
  lk.lock();
  auto other = std::unique_lock(m, std::defer_lock);
  other.lock();
  other.unlock();
}
"#,
    );
}

#[test]
fn local_mutex() {
    example(
        "local-mutex",
        r#"
#include <mutex>

int counter;

void bump() {
  std::mutex m; // want "the mutex `m` is local"
  std::lock_guard<std::mutex> guard(m);
  counter++;
}

void shared() {
  static std::mutex m;
  std::lock_guard<std::mutex> guard(m);
  counter++;
}
"#,
    );
}

#[test]
fn detached_thread_captures_by_reference() {
    example(
        "detached-thread-captures-by-reference",
        r#"
#include <thread>

void work(int &n);

void start() {
  int count = 0;
  std::thread([&count] { work(count); }).detach(); // want "the detached thread's lambda captures by reference"
  std::thread([count]() mutable { work(count); }).detach();
}
"#,
    );
}

#[test]
fn posix_error_compared_negative() {
    example(
        "posix-error-compared-negative",
        r#"
#include <pthread.h>

int lock(pthread_mutex_t *m) {
  if (pthread_mutex_lock(m) < 0) // want "`pthread_mutex_lock` returns 0 or a positive error number"
    return -1;
  if (pthread_mutex_unlock(m) != 0)
    return -1;
  return 0;
}
"#,
    );
}
