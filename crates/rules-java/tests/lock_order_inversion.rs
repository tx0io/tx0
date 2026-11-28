mod common;

use common::example;

#[test]
fn lock_order_inversion() {
    example(
        "lock-order-inversion",
        r#"
import java.util.concurrent.locks.ReentrantLock;

class Account {
  private final Object lockA = new Object();
  private final Object lockB = new Object();
  private final Object gate = new Object();
  private final Object first = new Object();
  private final Object second = new Object();
  private final ReentrantLock left = new ReentrantLock();
  private final ReentrantLock right = new ReentrantLock();

  void transfer() {
    synchronized (lockA) {
      synchronized (lockB) { // want "`Account.lockB` is taken here while `Account.lockA` is held"
        move();
      }
    }
  }

  void refund() {
    synchronized (lockB) {
      takeA();
    }
  }

  private void takeA() {
    synchronized (lockA) {
      move();
    }
  }

  void serialisedOne() {
    synchronized (gate) {
      synchronized (first) {
        synchronized (second) {
          move();
        }
      }
    }
  }

  void serialisedTwo() {
    synchronized (gate) {
      synchronized (second) {
        synchronized (first) {
          move();
        }
      }
    }
  }

  void explicitOne() {
    left.lock();
    try {
      right.lock(); // want "`Account.right` is taken here while `Account.left` is held"
      try {
        move();
      } finally {
        right.unlock();
      }
    } finally {
      left.unlock();
    }
  }

  synchronized void explicitTwo() {
    right.lock();
    try {
      left.lock();
      left.unlock();
    } finally {
      right.unlock();
    }
  }

  void sameOrder() {
    synchronized (lockA) {
      synchronized (gate) {
        move();
      }
    }
  }

  private void move() {
  }
}
"#,
    );
}
