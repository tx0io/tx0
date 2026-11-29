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

  static class ThemeReader {
    private static final java.util.concurrent.locks.ReentrantReadWriteLock lock = new java.util.concurrent.locks.ReentrantReadWriteLock();
    private static final java.util.concurrent.locks.Lock readLock = lock.readLock();
    private static final java.util.concurrent.locks.Lock writeLock = lock.writeLock();

    static void refresh() {
      readLock.unlock();
      writeLock.lock();
      try {
        load();
      } finally {
        readLock.lock();
        writeLock.unlock();
      }
    }

    static void load() {
    }

    static void read() {
      readLock.lock();
      try {
        writeLock.lock();
        writeLock.unlock();
      } finally {
        readLock.unlock();
      }
    }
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

  private final java.util.concurrent.locks.Lock putLock = new java.util.concurrent.locks.ReentrantLock();
  private final java.util.concurrent.locks.Lock takeLock = new java.util.concurrent.locks.ReentrantLock();

  void fullyLock() {
    putLock.lock();
    takeLock.lock();
    takeLock.unlock();
    putLock.unlock();
  }

  void drain() {
    takeLock.lock();
    try {
      move();
    } finally {
      takeLock.unlock();
      signalNotFull();
    }
  }

  private void signalNotFull() {
    putLock.lock();
    putLock.unlock();
  }

  private final Object syncLock = new Object();

  void closeIntoReader() {
    synchronized (syncLock) {
      synchronized (this) {
        syncUpTo();
      }
    }
  }

  void syncUpTo() {
    synchronized (syncLock) {
      move();
    }
  }

  private final java.util.concurrent.locks.Lock testLock = new java.util.concurrent.locks.ReentrantLock();

  synchronized void processResult() {
    reJoin();
  }

  synchronized void processEvent() {
    reJoin();
  }

  private void reJoin() {
    testLock.lock();
    try {
      joinInternal();
    } finally {
      testLock.unlock();
    }
  }

  private synchronized void joinInternal() {
    move();
  }

  private final java.util.concurrent.locks.Lock queueLock = new java.util.concurrent.locks.ReentrantLock();

  void setSuspended() {
    queueLock.lock();
    try {
      wakeUp(); // want "`this` is taken here while `Account.queueLock` is held, and `doWait` takes them"
    } finally {
      queueLock.unlock();
    }
  }

  private synchronized void wakeUp() {
    notify();
  }

  void waitForOthers() {
    queueLock.lock();
    try {
      doWait();
    } finally {
      queueLock.unlock();
    }
  }

  private synchronized void doWait() {
    queueLock.unlock();
    move();
    queueLock.lock();
  }

  private final Object outer = new Object();
  private final Object inner = new Object();

  void viaLambda() {
    synchronized (outer) {
      helper(); // want "`Account.inner` is taken here while `Account.outer` is held, and `helper` takes them"
    }
    Runnable r = () -> helper();
    r.run();
  }

  private void helper() {
    synchronized (inner) {
      takeOuter();
    }
  }

  private void takeOuter() {
    synchronized (outer) {
      move();
    }
  }

  private void move() {
  }
}
"#,
    );
}
