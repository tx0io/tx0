mod common;

use common::example;

#[test]
#[allow(clippy::too_many_lines)] // One example class.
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

  private final java.util.concurrent.locks.ReentrantReadWriteLock rw = new java.util.concurrent.locks.ReentrantReadWriteLock();
  private final java.util.concurrent.locks.Lock readLock = rw.readLock();
  private final java.util.concurrent.locks.Lock writeLock = rw.writeLock();

  void downgrade() {
    writeLock.lock();
    try {
      readLock.lock();
    } finally {
      writeLock.unlock();
    }
    readLock.unlock();
  }

  private final java.util.concurrent.locks.Lock third = new java.util.concurrent.locks.ReentrantLock();
  private final java.util.concurrent.locks.Lock fourth = new java.util.concurrent.locks.ReentrantLock();

  void released() {
    third.lock();
    try {
      move();
    } finally {
      third.unlock();
    }
    fourth.lock();
    try {
      third.lock();
      third.unlock();
    } finally {
      fourth.unlock();
    }
  }

  void releasedToo() {
    third.lock();
    try {
      move();
    } finally {
      third.unlock();
    }
    fourth.lock();
    fourth.unlock();
  }

  private void move() {
  }
}
"#,
    );
}
