mod common;

use common::example;

#[test]
fn unlock_outside_finally() {
    example(
        "unlock-outside-finally",
        r#"
import java.util.concurrent.locks.Lock;

class Account {
  private final Lock lock = null;
  private long balance;

  void deposit(long amount) {
    lock.lock(); // want "`lock` is not released in a `finally` block"
    balance += amount;
    lock.unlock();
  }

  void withdraw(long amount) {
    lock.lock();
    try {
      balance -= amount;
    } finally {
      lock.unlock();
    }
  }

  void acquire() {
    lock.lock();
  }
}
"#,
    );
}
