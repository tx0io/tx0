//! Rules about writes past the end of buffers, indexes off by one, and locks and threads.

mod common;

use common::example;

#[test]
fn terminator_past_full_read() {
    example(
        "terminator-past-full-read",
        r#"
#include <stdio.h>
#include <unistd.h>

int link_target(const char *path)
{
  char buf[256];
  ssize_t n = readlink(path, buf, sizeof buf);
  if (n < 0)
    return -1;
  buf[n] = '\0'; // want "`buf[n]` is one past the end of `buf` when `readlink` fills all of it"
  return buf[0];
}

int first_line(FILE *f)
{
  char line[80];
  size_t got;
  got = fread(line, 1, sizeof(line), f);
  line[got] = 0; // want "`line[got]` is one past the end of `line` when `fread` fills all of it"
  return line[0];
}

int room_left(int fd)
{
  char buf[64];
  ssize_t n;
  n = read(fd, buf, sizeof(buf) - 1);
  if (n <= 0)
    return -1;
  buf[n] = 0;
  return buf[0];
}

int length_checked(int fd)
{
  char buf[64];
  ssize_t n = read(fd, buf, sizeof buf);
  if (n <= 0 || n == sizeof buf)
    return -1;
  buf[n] = 0;
  return buf[0];
}

int checked_in_place(int fd)
{
  char buf[64];
  ssize_t n;
  if ((n = read(fd, buf, sizeof buf)) >= (ssize_t)sizeof buf)
    return -1;
  buf[n] = 0;
  return buf[0];
}

int stepped_back(int fd)
{
  char buf[64];
  ssize_t n = read(fd, buf, sizeof buf);
  if (n > 0 && buf[n - 1] == '\n')
    n--;
  buf[n] = 0;
  return buf[0];
}

int records(FILE *f)
{
  char rec[64];
  size_t got = fread(rec, 4, sizeof rec, f);
  rec[got] = 0;
  return rec[0];
}

int into_parameter(int fd, char buf[64])
{
  ssize_t n = read(fd, buf, 64);
  buf[n] = 0;
  return buf[0];
}
"#,
    );
}

#[test]
fn last_character_of_empty_string() {
    example(
        "last-character-of-empty-string",
        r#"
#include <stdio.h>
#include <string.h>

void chomp(FILE *f)
{
  char line[128];
  while (fgets(line, sizeof line, f)) {
    line[strlen(line) - 1] = '\0'; // want "`line` is indexed at its length minus one, which is before its start if it is empty"
    puts(line);
  }
}

int read_name(FILE *f, char *name, int size)
{
  if (!fgets(name, size, f))
    return -1;
  size_t n = strlen(name);
  if (name[n - 1] == '\n') // want "`name` is indexed at its length minus one"
    name[n - 1] = 0; // want "`name` is indexed at its length minus one"
  return 0;
}

int tested_length(FILE *f, char *s, int size)
{
  if (!fgets(s, size, f))
    return -1;
  size_t n = strlen(s);
  if (n == 0)
    return 0;
  return s[n - 1] == '\n';
}

int tested_in_place(FILE *f, char *s, int size)
{
  if (!fgets(s, size, f))
    return -1;
  size_t n = strlen(s);
  return n > 0 && s[n - 1] == '\n';
}

int tested_first(FILE *f, char *s, int size)
{
  if (!fgets(s, size, f) || s[0] == '\0')
    return 0;
  s[strlen(s) - 1] = 0;
  return 1;
}

int tested_pointer(FILE *f, char *s, int size)
{
  if (!fgets(s, size, f) || !*s)
    return 0;
  s[strlen(s) - 1] = 0;
  return 1;
}

int overwritten(FILE *f, char *s, int size)
{
  if (!fgets(s, size, f))
    return 0;
  strcpy(s, "x");
  return s[strlen(s) - 1];
}

int inspected(FILE *f, char *s, int size)
{
  if (!fgets(s, size, f))
    return 0;
  if (strstr(s, "\n"))
    s[strlen(s) - 1] = 0;
  return 1;
}

int not_read(const char *path)
{
  size_t n = strlen(path);
  return path[n - 1] == '/';
}

int changed(FILE *f, char *s, int size)
{
  if (!fgets(s, size, f))
    return 0;
  size_t n = strlen(s);
  n += 1;
  return s[n - 1];
}
"#,
    );
}

#[test]
fn condition_wait_without_loop() {
    example(
        "condition-wait-without-loop",
        r#"
#include <pthread.h>

struct queue {
  pthread_mutex_t lock;
  pthread_cond_t ready;
  int n;
};

int take(struct queue *q)
{
  pthread_mutex_lock(&q->lock);
  if (q->n == 0)
    pthread_cond_wait(&q->ready, &q->lock); // want "`pthread_cond_wait` is not in a loop that tests the condition again after it returns"
  int n = --q->n;
  pthread_mutex_unlock(&q->lock);
  return n;
}

int take_looping(struct queue *q)
{
  pthread_mutex_lock(&q->lock);
  while (q->n == 0)
    pthread_cond_wait(&q->ready, &q->lock);
  int n = --q->n;
  pthread_mutex_unlock(&q->lock);
  return n;
}

int wait_on(pthread_cond_t *c, pthread_mutex_t *m)
{
  pthread_cond_wait(c, m);
  return 0;
}

int forward(struct queue *q)
{
  return pthread_cond_wait(&q->ready, &q->lock);
}

static pthread_mutex_t done_lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t done = PTHREAD_COND_INITIALIZER;

void wait_done(void)
{
  pthread_mutex_lock(&done_lock);
  pthread_cond_wait(&done, &done_lock); // want "`pthread_cond_wait` is not in a loop"
  pthread_mutex_unlock(&done_lock);
}

void wait_some(struct queue *q, int timeout)
{
  if (timeout > 0)
    pthread_cond_wait(&q->ready, &q->lock);
}
"#,
    );
}

#[test]
fn index_at_allocation_size() {
    example(
        "index-at-allocation-size",
        r#"
#include <stdlib.h>
#include <string.h>

char *copy(const char *s, size_t len)
{
  char *p = malloc(len);
  if (!p)
    return NULL;
  memcpy(p, s, len);
  p[len] = '\0'; // want "`p[len]` is one past the end of the memory `malloc` allocated"
  return p;
}

int *counts(size_t n)
{
  int *c;
  c = calloc(n, sizeof *c);
  if (c)
    c[n] = -1; // want "`c[n]` is one past the end of the memory `calloc` allocated"
  return c;
}

char *copy_with_room(const char *s, size_t len)
{
  char *p = malloc(len + 1);
  if (!p)
    return NULL;
  memcpy(p, s, len);
  p[len] = '\0';
  return p;
}

char *shortened(const char *s, size_t len)
{
  char *p = malloc(len);
  if (!p)
    return NULL;
  len--;
  memcpy(p, s, len);
  p[len] = '\0';
  return p;
}

char *last(size_t len)
{
  char *p = malloc(len);
  if (p)
    p[len - 1] = '\0';
  return p;
}
"#,
    );
}

#[test]
fn byte_size_as_loop_count() {
    example(
        "byte-size-as-loop-count",
        r#"
#include <stddef.h>

static int counts[16];
static double weights[8];

void reset(void)
{
  for (size_t i = 0; i < sizeof counts; i++) // want "`sizeof counts` counts the bytes of `counts`, not its elements"
    counts[i] = 0;
  for (size_t i = 0; i < sizeof(weights); ++i) // want "`sizeof weights` counts the bytes of `weights`"
    weights[i] = 1.0;
}

void reset_right(void)
{
  char name[16];
  unsigned char raw[4];
  for (size_t i = 0; i < sizeof counts / sizeof counts[0]; i++)
    counts[i] = 0;
  for (size_t i = 0; i < sizeof name; i++)
    name[i] = 0;
  for (size_t i = 0; i < sizeof raw; i++)
    raw[i] = 0;
}

void bytes(void)
{
  unsigned char *b = (unsigned char *)counts;
  for (size_t i = 0; i < sizeof counts; i++)
    b[i] = 0;
}
"#,
    );
}

#[test]
fn pointer_offset_scaled_twice() {
    example(
        "pointer-offset-scaled-twice",
        r#"
#include <stddef.h>
#include <stdint.h>

uint32_t word_at(uint32_t *words, size_t i)
{
  return *(words + i * sizeof(uint32_t)); // want "this offset in bytes is scaled again by the size of what `words` points to"
}

struct rec { int a, b; };

struct rec *skip(struct rec *r)
{
  r += sizeof(struct rec); // want "this offset in bytes is scaled again by the size of what `r` points to"
  return r;
}

uint8_t byte_at(uint8_t *bytes, size_t i)
{
  return *(bytes + i * sizeof(uint32_t));
}

uint32_t *by_count(uint32_t *words, size_t len)
{
  return words + len / sizeof(uint32_t);
}

char *bytes_of(uint32_t *words, size_t i)
{
  return (char *)words + i * sizeof(uint32_t);
}
"#,
    );
}

#[test]
fn return_with_mutex_locked() {
    example(
        "return-with-mutex-locked",
        r#"
#include <pthread.h>

struct queue {
  pthread_mutex_t lock;
  int n;
};

int take(struct queue *q)
{
  pthread_mutex_lock(&q->lock);
  if (q->n == 0)
    return -1; // want "this return leaves `take` with `&q->lock` still locked"
  int n = --q->n;
  pthread_mutex_unlock(&q->lock);
  return n;
}

int take_unlocking(struct queue *q)
{
  pthread_mutex_lock(&q->lock);
  if (q->n == 0) {
    pthread_mutex_unlock(&q->lock);
    return -1;
  }
  int n = --q->n;
  pthread_mutex_unlock(&q->lock);
  return n;
}

int take_through_label(struct queue *q)
{
  int n = -1;
  pthread_mutex_lock(&q->lock);
  if (q->n == 0)
    goto out;
  n = --q->n;
out:
  pthread_mutex_unlock(&q->lock);
  return n;
}

int failed_lock(struct queue *q)
{
  if (pthread_mutex_lock(&q->lock) != 0)
    return -1;
  int n = q->n;
  pthread_mutex_unlock(&q->lock);
  return n;
}

void finish(struct queue *q);

int both_branches(struct queue *q, int *out)
{
  pthread_mutex_lock(&q->lock);
  if (q->n > 0) {
    *out = --q->n;
    pthread_mutex_unlock(&q->lock);
  } else {
    pthread_mutex_unlock(&q->lock);
    if (!out)
      return -1;
    *out = 0;
  }
  return 0;
}

int handed_on(struct queue *q)
{
  pthread_mutex_lock(&q->lock);
  if (q->n == 0) {
    finish(q);
    return -1;
  }
  pthread_mutex_unlock(&q->lock);
  return 0;
}
"#,
    );
}

#[test]
fn thread_gets_loop_variable_address() {
    example(
        "thread-gets-loop-variable-address",
        r#"
#include <pthread.h>

void *work(void *arg);

void start(pthread_t *threads, int n)
{
  for (int i = 0; i < n; i++)
    pthread_create(&threads[i], NULL, work, &i); // want "every thread gets the address of `i`, which the loop changes"
}

void start_copies(pthread_t *threads, int *ids, int n)
{
  for (int i = 0; i < n; i++) {
    ids[i] = i;
    pthread_create(&threads[i], NULL, work, &ids[i]);
  }
}

void start_joined(pthread_t *threads, int n)
{
  for (int i = 0; i < n; i++) {
    pthread_create(&threads[i], NULL, work, &i);
    pthread_join(threads[i], NULL);
  }
}

void start_one(pthread_t *thread)
{
  static int config;
  int value = 3;
  pthread_create(thread, NULL, work, &value);
  pthread_create(thread, NULL, work, &config);
}
"#,
    );
}

#[test]
fn strncpy_fills_whole_array() {
    example(
        "strncpy-fills-whole-array",
        r#"
#include <stdio.h>
#include <string.h>

void greet(const char *who)
{
  char name[32];
  strncpy(name, who, sizeof name); // want "`strncpy` leaves `name` without a terminating zero when the source fills it"
  printf("hello %s\n", name);
}

void greet_terminated(const char *who)
{
  char name[32];
  strncpy(name, who, sizeof name);
  name[sizeof name - 1] = '\0';
  printf("hello %s\n", name);
}

void greet_shorter(const char *who)
{
  char name[32] = "";
  strncpy(name, who, sizeof name - 1);
  printf("hello %s\n", name);
}

void field(char out[32], const char *who)
{
  strncpy(out, who, 32);
}

void literal(void)
{
  char name[32];
  strncpy(name, "nobody", sizeof name);
  puts(name);
}
"#,
    );
}

#[test]
fn append_to_uninitialized_buffer() {
    example(
        "append-to-uninitialized-buffer",
        r#"
#include <stdlib.h>
#include <string.h>

char *joined(const char *a, const char *b)
{
  char *p = malloc(strlen(a) + strlen(b) + 1);
  if (!p)
    return NULL;
  strcat(p, a); // want "`p` holds no string yet when this appends to it"
  strcat(p, b);
  return p;
}

void label(char *out, const char *name)
{
  char buf[64];
  strcat(buf, name); // want "`buf` holds no string yet when this appends to it"
  strcpy(out, buf);
}

char *joined_right(const char *a, const char *b)
{
  char *p = malloc(strlen(a) + strlen(b) + 1);
  if (p == NULL)
    return NULL;
  strcpy(p, a);
  strcat(p, b);
  return p;
}

void label_right(char *out, const char *name)
{
  char buf[64];
  buf[0] = '\0';
  strcat(buf, name);
  char empty[64] = "";
  strcat(empty, name);
  strcpy(out, buf);
}
"#,
    );
}

#[test]
fn truncation_test_off_by_one() {
    example(
        "truncation-test-off-by-one",
        r#"
#include <stdio.h>
#include <string.h>

int path_of(char *buf, size_t size, const char *dir, const char *name)
{
  int n = snprintf(buf, size, "%s/%s", dir, name);
  if (n < 0 || (size_t)n > size) // want "`snprintf` cut the output short also when its result equals `size`, which this test lets pass"
    return -1;
  return 0;
}

int copy_name(char *dst, const char *src, size_t size)
{
  if (strlcpy(dst, src, size) > size) // want "`strlcpy` cut the output short also when its result equals `size`"
    return -1;
  return 0;
}

int path_right(char *buf, size_t size, const char *dir, const char *name)
{
  int n = snprintf(buf, size, "%s/%s", dir, name);
  if (n < 0 || (size_t)n >= size)
    return -1;
  return 0;
}

int measured(const char *fmt, int value)
{
  int n = snprintf(NULL, 0, fmt, value);
  if (n <= 0)
    return -1;
  return n;
}

int fits(char *buf, size_t size, const char *dir)
{
  size_t n = strlcpy(buf, dir, size);
  return n < size;
}
"#,
    );
}

#[test]
fn comparison_assigned_to_result() {
    example(
        "comparison-assigned-to-result",
        r#"
#include <fcntl.h>
#include <unistd.h>

int first_byte(const char *path)
{
  int fd;
  char c = 0;
  if (fd = open(path, O_RDONLY) < 0) // want "`fd` gets the result of the comparison, not of `open(path, O_RDONLY)`"
    return -1;
  read(fd, &c, 1);
  close(fd);
  return c;
}

int first_byte_right(const char *path)
{
  int fd;
  char c = 0;
  if ((fd = open(path, O_RDONLY)) < 0)
    return -1;
  read(fd, &c, 1);
  close(fd);
  return c;
}

int failed(const char *path)
{
  int bad;
  if ((bad = access(path, R_OK) < 0))
    return 1;
  return 0;
}
"#,
    );
}

#[test]
fn lock_order_inversion() {
    example(
        "lock-order-inversion",
        r#"
#include <pthread.h>

static pthread_mutex_t accounts = PTHREAD_MUTEX_INITIALIZER;
static pthread_mutex_t journal = PTHREAD_MUTEX_INITIALIZER;
static int balance, entries;

void deposit(int amount)
{
  pthread_mutex_lock(&accounts);
  pthread_mutex_lock(&journal);
  balance += amount;
  entries++;
  pthread_mutex_unlock(&journal);
  pthread_mutex_unlock(&accounts);
}

void audit(void)
{
  pthread_mutex_lock(&journal);
  pthread_mutex_lock(&accounts); // want "`accounts` is locked while `journal` is held, but in `deposit` `journal` is locked while `accounts` is held"
  entries = balance;
  pthread_mutex_unlock(&accounts);
  pthread_mutex_unlock(&journal);
}

void apart(void)
{
  pthread_mutex_lock(&journal);
  entries = 0;
  pthread_mutex_unlock(&journal);
  pthread_mutex_lock(&accounts);
  balance = 0;
  pthread_mutex_unlock(&accounts);
}
"#,
    );
}

#[test]
fn loop_index_plus_one_past_end() {
    example(
        "loop-index-plus-one-past-end",
        r#"
static int samples[8];

int rises(void)
{
  int n = 0;
  for (int i = 0; i < 8; i++)
    if (samples[i + 1] > samples[i]) // want "`samples[i + 1]` is one past the end of `samples` on the last step of the loop"
      n++;
  return n;
}

int rises_counted(void)
{
  int n = 0;
  for (int i = 0; i < sizeof samples / sizeof samples[0]; i++)
    n += samples[i + 1] - samples[i]; // want "`samples[i + 1]` is one past the end"
  return n;
}

int rises_right(void)
{
  int n = 0;
  for (int i = 0; i < 8 - 1; i++)
    if (samples[i + 1] > samples[i])
      n++;
  return n;
}

int pairs(void)
{
  int n = 0;
  for (int i = 0; i < 8; i += 2)
    n += samples[i + 1] - samples[i];
  return n;
}

int rises_tested(void)
{
  int n = 0;
  for (int i = 0; i < 8; i++)
    if (i + 1 < 8 && samples[i + 1] > samples[i])
      n++;
  return n;
}
"#,
    );
}

#[test]
fn mutex_unlocked_twice() {
    example(
        "mutex-unlocked-twice",
        r#"
#include <pthread.h>

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static int counter;

void bump(void)
{
  pthread_mutex_lock(&lock);
  counter++;
  pthread_mutex_unlock(&lock);
  counter--;
  pthread_mutex_unlock(&lock); // want "`&lock` is unlocked again without being locked since the last unlock"
}

void bump_twice(void)
{
  pthread_mutex_lock(&lock);
  counter++;
  pthread_mutex_unlock(&lock);
  pthread_mutex_lock(&lock);
  counter++;
  pthread_mutex_unlock(&lock);
}
"#,
    );
}

#[test]
fn read_length_unchecked() {
    example(
        "read-length-unchecked",
        r#"
#include <string.h>
#include <unistd.h>

int copy_in(int fd, char *out)
{
  char buf[512];
  ssize_t n = read(fd, buf, sizeof buf);
  memcpy(out, buf, n); // want "`n` is -1 if `read` failed, and `memcpy` takes it as a length"
  return (int)n;
}

int copy_checked(int fd, char *out)
{
  char buf[512];
  ssize_t n = read(fd, buf, sizeof buf);
  if (n < 0)
    return -1;
  memcpy(out, buf, n);
  return (int)n;
}

void pump(int in, int out)
{
  char buf[512];
  ssize_t n;
  while ((n = read(in, buf, sizeof buf)) > 0)
    write(out, buf, n);
}
"#,
    );
}

#[test]
fn index_at_declared_length() {
    example(
        "index-at-declared-length",
        r#"
#define NAME_MAX 64
#define SLOTS 8

static int slots[SLOTS];

void set_name(char *dst, const char *src)
{
  char name[NAME_MAX];
  for (int i = 0; i < NAME_MAX && src[i]; i++)
    name[i] = src[i];
  name[NAME_MAX] = '\0'; // want "`name` has `NAME_MAX` elements, so `name[NAME_MAX]` is one past its end"
  name[NAME_MAX - 1] = '\0';
  char *end = &name[NAME_MAX];
  dst[0] = name[0] + (end - name);
}

void clear(void)
{
  for (int i = 0; i <= SLOTS; i++)
    slots[i] = 0; // want "on the last step `i` is `SLOTS`, the length of `slots`, one past its end"
  for (int i = 0; i < SLOTS; i++)
    slots[i] = 0;
}
"#,
    );
}
