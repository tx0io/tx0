//! Rules for undefined behaviour of the standard library and of threads.

use super::common;

use common::example;

#[test]
fn comparator_not_strict() {
    example(
        "comparator-not-strict",
        r#"
#include <algorithm>
#include <string>
#include <vector>

struct Item {
  int rank;
  std::string name;
};

void order(std::vector<int> &v, std::vector<Item> &items) {
  std::sort(v.begin(), v.end(), [](int a, int b) { return a <= b; }); // want "`std::sort` needs a strict ordering, but `<=` is true for equal elements"
  std::stable_sort(items.begin(), items.end(),
                   [](const Item &x, const Item &y) { return x.rank >= y.rank; }); // want "but `>=` is true"
  std::sort(v.begin(), v.end(), [](int a, int b) { return a < b; });
  std::sort(items.begin(), items.end(), [](const Item &x, const Item &y) { return x.rank <= 3; });
  std::sort(items.begin(), items.end(), [](const Item &x, const Item &y) { return x.rank <= y.name.size(); });
  auto at = std::lower_bound(v.begin(), v.end(), 3, [](int a, int b) { return a <= b; });
  (void)at;
  auto fits = std::count_if(v.begin(), v.end(), [](int a) { return a <= 4; });
  (void)fits;
}
"#,
    );
}

#[test]
fn reference_to_temporary_from_min_max() {
    example(
        "reference-to-temporary-from-min-max",
        r#"
#include <algorithm>

int use(int n);

int limits(int count, int size, const int &floor) {
  const int &limit = std::max(count, 16); // want "`limit` refers to what `std::max` returns, which may be the temporary `16`"
  const auto &least = std::min(size, count + 1); // want "which may be the temporary `count + 1`"
  const int &kept = std::min(size, count);
  const int &bounded = std::max(floor, size);
  int copy = std::max(count, 16);
  return use(limit) + use(least) + use(kept) + use(bounded) + copy;
}
"#,
    );
}

#[test]
fn element_reference_after_growth() {
    example(
        "element-reference-after-growth",
        r#"
#include <string>
#include <vector>

struct Item {
  int count;
};

int grow(std::vector<Item> items, std::string text) {
  Item &last = items.back();
  items.push_back(Item{});
  last.count++; // want "`last` points into `items`, which `push_back` may have reallocated"
  const char *p = text.data();
  text.append("more");
  int first = p[0]; // want "`p` points into `text`, which `append` may have reallocated"
  auto it = items.begin();
  items.clear();
  it = items.begin();
  int n = static_cast<int>(it - items.begin());
  return first + n;
}

int reserved(std::vector<int> v) {
  v.reserve(16);
  int &front = v.front();
  v.push_back(1);
  return front;
}

int copied(std::vector<int> v) {
  int value = v[0];
  v.push_back(value);
  return value;
}

int before(std::vector<int> v) {
  int &front = v.front();
  int seen = front;
  v.push_back(seen);
  return seen;
}
"#,
    );
}

#[test]
fn copy_assignment_not_self_safe() {
    example(
        "copy-assignment-not-self-safe",
        r#"
#include <cstring>

class Buffer {
public:
  Buffer &operator=(const Buffer &other) {
    delete[] data_; // want "on self-assignment `other` is this object"
    size_ = other.size_;
    data_ = new char[size_];
    std::memcpy(data_, other.data_, size_);
    return *this;
  }

private:
  char *data_ = nullptr;
  unsigned long size_ = 0;
};

class Checked {
public:
  Checked &operator=(const Checked &other) {
    if (this == &other)
      return *this;
    delete[] data_;
    data_ = new char[other.size_];
    size_ = other.size_;
    return *this;
  }

private:
  char *data_ = nullptr;
  unsigned long size_ = 0;
};

class Ordered {
public:
  Ordered &operator=(const Ordered &other) {
    char *fresh = new char[other.size_];
    std::memcpy(fresh, other.data_, other.size_);
    delete[] data_;
    data_ = fresh;
    size_ = other.size_;
    return *this;
  }

private:
  char *data_ = nullptr;
  unsigned long size_ = 0;
};
"#,
    );
}

#[test]
fn double_checked_lock_not_atomic() {
    example(
        "double-checked-lock-not-atomic",
        r#"
#include <atomic>
#include <mutex>

struct Config {
  int value;
};

static Config *instance = nullptr;
static std::atomic<Config *> shared{nullptr};
static std::mutex guard;

Config *get() {
  if (instance == nullptr) { // want "`instance` is read here without the lock that guards its assignment"
    std::lock_guard<std::mutex> lock(guard);
    if (instance == nullptr)
      instance = new Config{1};
  }
  return instance;
}

Config *get_shared() {
  if (!shared) {
    std::lock_guard<std::mutex> lock(guard);
    if (!shared)
      shared = new Config{2};
  }
  return shared;
}

Config *get_locked() {
  std::lock_guard<std::mutex> lock(guard);
  if (instance == nullptr)
    instance = new Config{3};
  return instance;
}
"#,
    );
}

#[test]
fn index_after_reserve() {
    example(
        "index-after-reserve",
        r#"
#include <vector>

int fill(int n) {
  std::vector<int> v;
  v.reserve(n);
  v[0] = 1; // want "`v` has no elements yet: `reserve` adds none"
  std::vector<int> w;
  w.reserve(n);
  w.push_back(1);
  w[0] = 2;
  std::vector<int> u;
  u.resize(n);
  u[0] = 3;
  std::vector<int> sized(4);
  sized.reserve(8);
  sized[0] = 4;
  return v[0] + w[0] + u[0] + sized[0];
}
"#,
    );
}

#[test]
fn mutex_locked_twice() {
    example(
        "mutex-locked-twice",
        r#"
#include <map>
#include <mutex>
#include <shared_mutex>

class Cache {
public:
  void put(int k, int v) {
    std::lock_guard<std::mutex> lock(mutex_);
    map_[k] = v;
    trim(); // want "`trim` locks `mutex_`, which is already locked here"
  }

  void again(int k) {
    std::lock_guard<std::mutex> lock(mutex_);
    map_.erase(k);
    std::lock_guard<std::mutex> second(mutex_); // want "`mutex_` is locked again while this function holds it"
  }

  void trim() {
    std::lock_guard<std::mutex> lock(mutex_);
    if (map_.size() > 10)
      map_.clear();
  }

  void safe(int k) {
    {
      std::lock_guard<std::mutex> lock(mutex_);
      map_.erase(k);
    }
    trim();
  }

  void other(int k) {
    std::lock_guard<std::recursive_mutex> lock(nested_);
    map_.erase(k);
    trim();
  }

private:
  std::map<int, int> map_;
  std::mutex mutex_;
  std::recursive_mutex nested_;
};
"#,
    );
}
