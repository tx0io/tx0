# Signatures of java.util.function. Each interface is marked as functional by its one
# abstract method.
package java.util.function

interface Function<T, R>
  abstract R apply(T)
  <V> Function<V, R> compose(Function<? super V, ? extends T>)
  <V> Function<T, V> andThen(Function<? super R, ? extends V>)
  static <T> Function<T, T> identity()

interface BiFunction<T, U, R>
  abstract R apply(T, U)
  <V> BiFunction<T, U, V> andThen(Function<? super R, ? extends V>)

interface Supplier<T>
  abstract T get()

interface Consumer<T>
  abstract void accept(T)
  Consumer<T> andThen(Consumer<? super T>)

interface BiConsumer<T, U>
  abstract void accept(T, U)
  BiConsumer<T, U> andThen(BiConsumer<? super T, ? super U>)

interface Predicate<T>
  abstract boolean test(T)
  Predicate<T> and(Predicate<? super T>)
  Predicate<T> or(Predicate<? super T>)
  Predicate<T> negate()
  static <T> Predicate<T> isEqual(Object)
  static <T> Predicate<T> not(Predicate<? super T>)

interface BiPredicate<T, U>
  abstract boolean test(T, U)
  BiPredicate<T, U> and(BiPredicate<? super T, ? super U>)
  BiPredicate<T, U> or(BiPredicate<? super T, ? super U>)
  BiPredicate<T, U> negate()

interface UnaryOperator<T> extends Function<T, T>
  static <T> UnaryOperator<T> identity()

interface BinaryOperator<T> extends BiFunction<T, T, T>

interface IntFunction<R>
  abstract R apply(int)

interface LongFunction<R>
  abstract R apply(long)

interface DoubleFunction<R>
  abstract R apply(double)

interface ToIntFunction<T>
  abstract int applyAsInt(T)

interface ToLongFunction<T>
  abstract long applyAsLong(T)

interface ToDoubleFunction<T>
  abstract double applyAsDouble(T)

interface ToIntBiFunction<T, U>
  abstract int applyAsInt(T, U)

interface IntPredicate
  abstract boolean test(int)

interface LongPredicate
  abstract boolean test(long)

interface DoublePredicate
  abstract boolean test(double)

interface IntUnaryOperator
  abstract int applyAsInt(int)

interface LongUnaryOperator
  abstract long applyAsLong(long)

interface DoubleUnaryOperator
  abstract double applyAsDouble(double)

interface IntBinaryOperator
  abstract int applyAsInt(int, int)

interface LongBinaryOperator
  abstract long applyAsLong(long, long)

interface DoubleBinaryOperator
  abstract double applyAsDouble(double, double)

interface IntConsumer
  abstract void accept(int)

interface LongConsumer
  abstract void accept(long)

interface DoubleConsumer
  abstract void accept(double)

interface IntSupplier
  abstract int getAsInt()

interface LongSupplier
  abstract long getAsLong()

interface DoubleSupplier
  abstract double getAsDouble()

interface BooleanSupplier
  abstract boolean getAsBoolean()

interface ObjIntConsumer<T>
  abstract void accept(T, int)

interface IntToLongFunction
  abstract long applyAsLong(int)

interface IntToDoubleFunction
  abstract double applyAsDouble(int)
