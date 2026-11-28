# Signatures of java.util.concurrent and java.util.concurrent.atomic.
package java.util.concurrent
import java.io.Serializable
import java.util.Collection
import java.util.List
import java.util.Map
import java.util.Set
import java.util.Queue
import java.util.AbstractMap
import java.util.AbstractQueue
import java.util.function.BiConsumer
import java.util.function.BiFunction
import java.util.function.Consumer
import java.util.function.Function
import java.util.function.Supplier

interface Callable<V>
  abstract V call()

interface Executor
  abstract void execute(Runnable)

interface Future<V>
  abstract boolean cancel(boolean)
  abstract boolean isCancelled()
  abstract boolean isDone()
  abstract V get()
  abstract V get(long, TimeUnit)

interface CompletionStage<T>
  abstract <U> CompletionStage<U> thenApply(Function<? super T, ? extends U>)
  abstract CompletionStage<Void> thenAccept(Consumer<? super T>)
  abstract CompletionStage<Void> thenRun(Runnable)
  abstract CompletableFuture<T> toCompletableFuture()

class CompletableFuture<T> implements Future<T>, CompletionStage<T>
  new()
  <U> CompletableFuture<U> thenApply(Function<? super T, ? extends U>)
  <U> CompletableFuture<U> thenApplyAsync(Function<? super T, ? extends U>)
  CompletableFuture<Void> thenAccept(Consumer<? super T>)
  CompletableFuture<Void> thenRun(Runnable)
  <U> CompletableFuture<U> thenCompose(Function<? super T, ? extends CompletionStage<U>>)
  CompletableFuture<T> exceptionally(Function<Throwable, ? extends T>)
  <U> CompletableFuture<U> handle(BiFunction<? super T, Throwable, ? extends U>)
  CompletableFuture<T> whenComplete(BiConsumer<? super T, ? super Throwable>)
  CompletableFuture<T> toCompletableFuture()
  boolean complete(T)
  boolean completeExceptionally(Throwable)
  T join()
  T getNow(T)
  T get()
  T get(long, TimeUnit)
  boolean isDone()
  boolean cancel(boolean)
  boolean isCancelled()
  static <U> CompletableFuture<U> supplyAsync(Supplier<U>)
  static <U> CompletableFuture<U> supplyAsync(Supplier<U>, Executor)
  static CompletableFuture<Void> runAsync(Runnable)
  static CompletableFuture<Void> runAsync(Runnable, Executor)
  static <U> CompletableFuture<U> completedFuture(U)
  static CompletableFuture<Void> allOf(CompletableFuture<?>...)
  static CompletableFuture<Object> anyOf(CompletableFuture<?>...)

interface ExecutorService extends Executor, AutoCloseable
  abstract void shutdown()
  abstract List<Runnable> shutdownNow()
  abstract boolean isShutdown()
  abstract boolean isTerminated()
  abstract boolean awaitTermination(long, TimeUnit)
  abstract <T> Future<T> submit(Callable<T>)
  abstract <T> Future<T> submit(Runnable, T)
  abstract Future<?> submit(Runnable)
  abstract <T> List<Future<T>> invokeAll(Collection<? extends Callable<T>>)
  void close()

interface ScheduledExecutorService extends ExecutorService
  abstract ScheduledFuture<?> schedule(Runnable, long, TimeUnit)
  abstract <V> ScheduledFuture<V> schedule(Callable<V>, long, TimeUnit)
  abstract ScheduledFuture<?> scheduleAtFixedRate(Runnable, long, long, TimeUnit)
  abstract ScheduledFuture<?> scheduleWithFixedDelay(Runnable, long, long, TimeUnit)

interface ScheduledFuture<V> extends Future<V>

class Executors
  static ExecutorService newFixedThreadPool(int)
  static ExecutorService newCachedThreadPool()
  static ExecutorService newSingleThreadExecutor()
  static ExecutorService newWorkStealingPool()
  static ExecutorService newVirtualThreadPerTaskExecutor()
  static ScheduledExecutorService newScheduledThreadPool(int)
  static ScheduledExecutorService newSingleThreadScheduledExecutor()

interface ConcurrentMap<K, V> extends Map<K, V>

class ConcurrentHashMap<K, V> extends AbstractMap<K, V> implements ConcurrentMap<K, V>, Serializable
  new()
  new(int)
  new(int, float)
  new(int, float, int)
  new(Map<? extends K, ? extends V>)
  static <K> Set<K> newKeySet()

interface BlockingQueue<E> extends Queue<E>
  abstract void put(E)
  abstract E take()
  abstract boolean offer(E, long, TimeUnit)
  abstract E poll(long, TimeUnit)

class LinkedBlockingQueue<E> extends AbstractQueue<E> implements BlockingQueue<E>, Serializable
  new()
  new(int)
  new(Collection<? extends E>)

class ArrayBlockingQueue<E> extends AbstractQueue<E> implements BlockingQueue<E>, Serializable
  new(int)
  new(int, boolean)

class CopyOnWriteArrayList<E> implements List<E>, java.util.RandomAccess, Cloneable, Serializable
  new()
  new(Collection<? extends E>)

class CopyOnWriteArraySet<E> extends java.util.AbstractSet<E> implements Serializable
  new()

class ConcurrentLinkedQueue<E> extends AbstractQueue<E> implements Queue<E>, Serializable
  new()

class CountDownLatch
  new(int)
  void await()
  boolean await(long, TimeUnit)
  void countDown()
  long getCount()

class Semaphore implements Serializable
  new(int)
  new(int, boolean)
  void acquire()
  void release()
  boolean tryAcquire()

enum TimeUnit
  NANOSECONDS
  MICROSECONDS
  MILLISECONDS
  SECONDS
  MINUTES
  HOURS
  DAYS
  long toMillis(long)
  long toSeconds(long)
  long toNanos(long)
  void sleep(long)

class ExecutionException extends Exception
  new(String, Throwable)
  new(Throwable)

class TimeoutException extends Exception
  new()
  new(String)

package java.util.concurrent.atomic
import java.io.Serializable

class AtomicInteger extends Number implements Serializable
  new()
  new(int)
  int get()
  void set(int)
  int getAndSet(int)
  int incrementAndGet()
  int decrementAndGet()
  int getAndIncrement()
  int getAndDecrement()
  int addAndGet(int)
  int getAndAdd(int)
  boolean compareAndSet(int, int)
  int intValue()
  long longValue()
  float floatValue()
  double doubleValue()

class AtomicLong extends Number implements Serializable
  new()
  new(long)
  long get()
  void set(long)
  long getAndSet(long)
  long incrementAndGet()
  long decrementAndGet()
  long getAndIncrement()
  long getAndDecrement()
  long addAndGet(long)
  long getAndAdd(long)
  boolean compareAndSet(long, long)
  int intValue()
  long longValue()
  float floatValue()
  double doubleValue()

class AtomicBoolean implements Serializable
  new()
  new(boolean)
  boolean get()
  void set(boolean)
  boolean getAndSet(boolean)
  boolean compareAndSet(boolean, boolean)

class AtomicReference<V> implements Serializable
  new()
  new(V)
  V get()
  void set(V)
  V getAndSet(V)
  boolean compareAndSet(V, V)
