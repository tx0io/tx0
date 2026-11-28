# Signatures of java.util.
package java.util
import java.io.Serializable
import java.util.function.BiConsumer
import java.util.function.BiFunction
import java.util.function.Consumer
import java.util.function.Function
import java.util.function.IntFunction
import java.util.function.Predicate
import java.util.function.Supplier
import java.util.function.ToIntFunction
import java.util.function.ToLongFunction
import java.util.function.ToDoubleFunction
import java.util.function.UnaryOperator
import java.util.stream.Stream

interface Iterator<E>
  abstract boolean hasNext()
  abstract E next()
  void remove()
  void forEachRemaining(Consumer<? super E>)

interface ListIterator<E> extends Iterator<E>
  abstract boolean hasPrevious()
  abstract E previous()
  abstract int nextIndex()
  abstract int previousIndex()
  abstract void set(E)
  abstract void add(E)

interface Enumeration<E>
  abstract boolean hasMoreElements()
  abstract E nextElement()
  Iterator<E> asIterator()

interface RandomAccess

interface Collection<E> extends Iterable<E>
  abstract int size()
  abstract boolean isEmpty()
  abstract boolean contains(Object)
  abstract Iterator<E> iterator()
  abstract Object[] toArray()
  abstract <T> T[] toArray(T[])
  <T> T[] toArray(IntFunction<T[]>)
  abstract boolean add(E)
  abstract boolean remove(Object)
  abstract boolean containsAll(Collection<?>)
  abstract boolean addAll(Collection<? extends E>)
  abstract boolean removeAll(Collection<?>)
  boolean removeIf(Predicate<? super E>)
  abstract boolean retainAll(Collection<?>)
  abstract void clear()
  Stream<E> stream()
  Stream<E> parallelStream()

interface SequencedCollection<E> extends Collection<E>
  E getFirst()
  E getLast()
  E removeFirst()
  E removeLast()
  void addFirst(E)
  void addLast(E)

interface List<E> extends SequencedCollection<E>
  abstract int size()
  abstract boolean isEmpty()
  abstract boolean contains(Object)
  abstract boolean add(E)
  abstract void add(int, E)
  abstract boolean remove(Object)
  abstract E remove(int)
  abstract E get(int)
  abstract E set(int, E)
  abstract int indexOf(Object)
  abstract int lastIndexOf(Object)
  abstract boolean addAll(Collection<? extends E>)
  abstract boolean addAll(int, Collection<? extends E>)
  abstract List<E> subList(int, int)
  abstract ListIterator<E> listIterator()
  abstract ListIterator<E> listIterator(int)
  void sort(Comparator<? super E>)
  void replaceAll(UnaryOperator<E>)
  List<E> reversed()
  static <T> List<T> of(T...)
  static <T> List<T> copyOf(Collection<? extends T>)

interface Set<E> extends Collection<E>
  static <T> Set<T> of(T...)
  static <T> Set<T> copyOf(Collection<? extends T>)

interface SequencedSet<E> extends SequencedCollection<E>, Set<E>

interface SortedSet<E> extends Set<E>, SequencedSet<E>
  abstract Comparator<? super E> comparator()
  abstract E first()
  abstract E last()
  abstract SortedSet<E> headSet(E)
  abstract SortedSet<E> tailSet(E)
  abstract SortedSet<E> subSet(E, E)

interface NavigableSet<E> extends SortedSet<E>
  abstract E lower(E)
  abstract E floor(E)
  abstract E ceiling(E)
  abstract E higher(E)
  abstract E pollFirst()
  abstract E pollLast()
  abstract NavigableSet<E> descendingSet()

interface Queue<E> extends Collection<E>
  abstract boolean offer(E)
  abstract E remove()
  abstract boolean remove(Object)
  abstract E poll()
  abstract E element()
  abstract E peek()

interface Deque<E> extends Queue<E>, SequencedCollection<E>
  abstract void addFirst(E)
  abstract void addLast(E)
  abstract boolean offerFirst(E)
  abstract boolean offerLast(E)
  abstract E removeFirst()
  abstract E removeLast()
  abstract E pollFirst()
  abstract E pollLast()
  abstract E getFirst()
  abstract E getLast()
  abstract E peekFirst()
  abstract E peekLast()
  abstract void push(E)
  abstract E pop()
  abstract Iterator<E> descendingIterator()

interface Map<K, V>
  abstract int size()
  abstract boolean isEmpty()
  abstract boolean containsKey(Object)
  abstract boolean containsValue(Object)
  abstract V get(Object)
  V getOrDefault(Object, V)
  abstract V put(K, V)
  V putIfAbsent(K, V)
  abstract V remove(Object)
  boolean remove(Object, Object)
  abstract void putAll(Map<? extends K, ? extends V>)
  abstract void clear()
  abstract Set<K> keySet()
  abstract Collection<V> values()
  abstract Set<Map.Entry<K, V>> entrySet()
  void forEach(BiConsumer<? super K, ? super V>)
  V computeIfAbsent(K, Function<? super K, ? extends V>)
  V computeIfPresent(K, BiFunction<? super K, ? super V, ? extends V>)
  V compute(K, BiFunction<? super K, ? super V, ? extends V>)
  V merge(K, V, BiFunction<? super V, ? super V, ? extends V>)
  V replace(K, V)
  boolean replace(K, V, V)
  void replaceAll(BiFunction<? super K, ? super V, ? extends V>)
  static <K, V> Map<K, V> of()
  static <K, V> Map<K, V> of(K, V)
  static <K, V> Map<K, V> of(K, V, K, V)
  static <K, V> Map<K, V> of(K, V, K, V, K, V)
  static <K, V> Map<K, V> of(K, V, K, V, K, V, K, V)
  static <K, V> Map<K, V> of(K, V, K, V, K, V, K, V, K, V)
  static <K, V> Map<K, V> copyOf(Map<? extends K, ? extends V>)
  static <K, V> Map.Entry<K, V> entry(K, V)

interface Map.Entry<K, V>
  abstract K getKey()
  abstract V getValue()
  abstract V setValue(V)

interface SequencedMap<K, V> extends Map<K, V>

interface SortedMap<K, V> extends SequencedMap<K, V>
  abstract Comparator<? super K> comparator()
  abstract K firstKey()
  abstract K lastKey()
  abstract SortedMap<K, V> headMap(K)
  abstract SortedMap<K, V> tailMap(K)
  abstract SortedMap<K, V> subMap(K, K)

interface NavigableMap<K, V> extends SortedMap<K, V>
  abstract Map.Entry<K, V> firstEntry()
  abstract Map.Entry<K, V> lastEntry()
  abstract Map.Entry<K, V> floorEntry(K)
  abstract Map.Entry<K, V> ceilingEntry(K)
  abstract K floorKey(K)
  abstract K ceilingKey(K)
  abstract K lowerKey(K)
  abstract K higherKey(K)
  abstract NavigableMap<K, V> descendingMap()

abstract class AbstractCollection<E> implements Collection<E>
  new()

abstract class AbstractList<E> extends AbstractCollection<E> implements List<E>
  new()

abstract class AbstractSequentialList<E> extends AbstractList<E>
  new()

abstract class AbstractSet<E> extends AbstractCollection<E> implements Set<E>
  new()

abstract class AbstractQueue<E> extends AbstractCollection<E> implements Queue<E>
  new()

abstract class AbstractMap<K, V> implements Map<K, V>
  new()

class ArrayList<E> extends AbstractList<E> implements List<E>, RandomAccess, Cloneable, Serializable
  new()
  new(int)
  new(Collection<? extends E>)
  void ensureCapacity(int)
  void trimToSize()
  Object clone()

class LinkedList<E> extends AbstractSequentialList<E> implements List<E>, Deque<E>, Cloneable, Serializable
  new()
  new(Collection<? extends E>)
  Object clone()

class Vector<E> extends AbstractList<E> implements List<E>, RandomAccess, Cloneable, Serializable
  new()
  new(int)
  new(int, int)
  new(Collection<? extends E>)
  void addElement(E)
  E elementAt(int)
  E firstElement()
  E lastElement()
  Enumeration<E> elements()

class Stack<E> extends Vector<E>
  new()
  E push(E)
  E pop()
  E peek()
  boolean empty()
  int search(Object)

class HashSet<E> extends AbstractSet<E> implements Set<E>, Cloneable, Serializable
  new()
  new(int)
  new(int, float)
  new(Collection<? extends E>)
  Object clone()

class LinkedHashSet<E> extends HashSet<E> implements SequencedSet<E>, Cloneable, Serializable
  new()
  new(int)
  new(int, float)
  new(Collection<? extends E>)

class TreeSet<E> extends AbstractSet<E> implements NavigableSet<E>, Cloneable, Serializable
  new()
  new(Comparator<? super E>)
  new(Collection<? extends E>)
  new(SortedSet<E>)

class HashMap<K, V> extends AbstractMap<K, V> implements Map<K, V>, Cloneable, Serializable
  new()
  new(int)
  new(int, float)
  new(Map<? extends K, ? extends V>)
  Object clone()

class LinkedHashMap<K, V> extends HashMap<K, V> implements SequencedMap<K, V>
  new()
  new(int)
  new(int, float)
  new(int, float, boolean)
  new(Map<? extends K, ? extends V>)

class TreeMap<K, V> extends AbstractMap<K, V> implements NavigableMap<K, V>, Cloneable, Serializable
  new()
  new(Comparator<? super K>)
  new(Map<? extends K, ? extends V>)
  new(SortedMap<K, ? extends V>)

class Hashtable<K, V> extends Dictionary<K, V> implements Map<K, V>, Cloneable, Serializable
  new()
  new(int)
  new(int, float)
  new(Map<? extends K, ? extends V>)
  Enumeration<K> keys()
  Enumeration<V> elements()

abstract class Dictionary<K, V>
  new()

class Properties extends Hashtable<Object, Object>
  new()
  new(Properties)
  String getProperty(String)
  String getProperty(String, String)
  Object setProperty(String, String)
  void load(java.io.InputStream)
  void load(java.io.Reader)
  Set<String> stringPropertyNames()

class IdentityHashMap<K, V> extends AbstractMap<K, V> implements Map<K, V>, Serializable, Cloneable
  new()
  new(int)
  new(Map<? extends K, ? extends V>)

class WeakHashMap<K, V> extends AbstractMap<K, V> implements Map<K, V>
  new()
  new(int)
  new(Map<? extends K, ? extends V>)

class EnumMap<K extends Enum<K>, V> extends AbstractMap<K, V> implements Serializable, Cloneable
  new(Class<K>)
  new(EnumMap<K, ? extends V>)
  new(Map<K, ? extends V>)

abstract class EnumSet<E extends Enum<E>> extends AbstractSet<E> implements Cloneable, Serializable
  static <E extends Enum<E>> EnumSet<E> noneOf(Class<E>)
  static <E extends Enum<E>> EnumSet<E> allOf(Class<E>)
  static <E extends Enum<E>> EnumSet<E> of(E, E...)
  static <E extends Enum<E>> EnumSet<E> copyOf(Collection<E>)
  static <E extends Enum<E>> EnumSet<E> range(E, E)

class ArrayDeque<E> extends AbstractCollection<E> implements Deque<E>, Cloneable, Serializable
  new()
  new(int)
  new(Collection<? extends E>)

class PriorityQueue<E> extends AbstractQueue<E> implements Serializable
  new()
  new(int)
  new(Comparator<? super E>)
  new(int, Comparator<? super E>)
  new(Collection<? extends E>)
  new(PriorityQueue<? extends E>)
  new(SortedSet<? extends E>)

class BitSet implements Cloneable, Serializable
  new()
  new(int)
  void set(int)
  void set(int, boolean)
  void set(int, int)
  void clear(int)
  void clear()
  boolean get(int)
  int cardinality()
  int nextSetBit(int)
  int length()
  int size()
  boolean isEmpty()

final class Optional<T>
  static <T> Optional<T> of(T)
  static <T> Optional<T> ofNullable(T)
  static <T> Optional<T> empty()
  T get()
  boolean isPresent()
  boolean isEmpty()
  void ifPresent(Consumer<? super T>)
  void ifPresentOrElse(Consumer<? super T>, Runnable)
  Optional<T> filter(Predicate<? super T>)
  <U> Optional<U> map(Function<? super T, ? extends U>)
  <U> Optional<U> flatMap(Function<? super T, ? extends Optional<? extends U>>)
  Optional<T> or(Supplier<? extends Optional<? extends T>>)
  Stream<T> stream()
  T orElse(T)
  T orElseGet(Supplier<? extends T>)
  T orElseThrow()
  <X extends Throwable> T orElseThrow(Supplier<? extends X>)
  boolean equals(Object)
  int hashCode()
  String toString()

final class OptionalInt
  int getAsInt()
  boolean isPresent()
  int orElse(int)

final class OptionalLong
  long getAsLong()
  boolean isPresent()
  long orElse(long)

final class OptionalDouble
  double getAsDouble()
  boolean isPresent()
  double orElse(double)

final class Objects
  static boolean equals(Object, Object)
  static boolean deepEquals(Object, Object)
  static int hashCode(Object)
  static int hash(Object...)
  static String toString(Object)
  static String toString(Object, String)
  static boolean isNull(Object)
  static boolean nonNull(Object)
  static <T> T requireNonNull(T)
  static <T> T requireNonNull(T, String)
  static <T> T requireNonNull(T, Supplier<String>)
  static <T> T requireNonNullElse(T, T)
  static <T> T requireNonNullElseGet(T, Supplier<? extends T>)
  static <T> int compare(T, T, Comparator<? super T>)
  static int checkIndex(int, int)

class Arrays
  static <T> List<T> asList(T...)
  static String toString(Object[])
  static String toString(int[])
  static String toString(long[])
  static String toString(byte[])
  static String toString(char[])
  static String toString(double[])
  static String toString(float[])
  static String toString(short[])
  static String toString(boolean[])
  static String deepToString(Object[])
  static boolean equals(Object[], Object[])
  static boolean equals(int[], int[])
  static boolean equals(long[], long[])
  static boolean equals(byte[], byte[])
  static boolean equals(char[], char[])
  static boolean equals(double[], double[])
  static boolean equals(float[], float[])
  static boolean equals(short[], short[])
  static boolean equals(boolean[], boolean[])
  static boolean deepEquals(Object[], Object[])
  static int hashCode(Object[])
  static int hashCode(int[])
  static int hashCode(long[])
  static int hashCode(byte[])
  static int hashCode(char[])
  static int hashCode(double[])
  static int hashCode(float[])
  static int hashCode(short[])
  static int hashCode(boolean[])
  static <T> Stream<T> stream(T[])
  static java.util.stream.IntStream stream(int[])
  static java.util.stream.LongStream stream(long[])
  static java.util.stream.DoubleStream stream(double[])

class Collections
  static <T> List<T> emptyList()
  static <T> Set<T> emptySet()
  static <K, V> Map<K, V> emptyMap()
  static <T> List<T> singletonList(T)
  static <T> Set<T> singleton(T)
  static <K, V> Map<K, V> singletonMap(K, V)
  static <T> List<T> unmodifiableList(List<? extends T>)
  static <T> Set<T> unmodifiableSet(Set<? extends T>)
  static <K, V> Map<K, V> unmodifiableMap(Map<? extends K, ? extends V>)
  static <T> Collection<T> unmodifiableCollection(Collection<? extends T>)
  static <T> List<T> synchronizedList(List<T>)
  static <T> Set<T> synchronizedSet(Set<T>)
  static <K, V> Map<K, V> synchronizedMap(Map<K, V>)
  static <T> void sort(List<T>)
  static <T> void sort(List<T>, Comparator<? super T>)
  static void reverse(List<?>)
  static void shuffle(List<?>)
  static void shuffle(List<?>, Random)
  static <T> T max(Collection<? extends T>)
  static <T> T max(Collection<? extends T>, Comparator<? super T>)
  static <T> T min(Collection<? extends T>)
  static <T> T min(Collection<? extends T>, Comparator<? super T>)
  static <T> List<T> nCopies(int, T)
  static <T> boolean addAll(Collection<? super T>, T...)
  static int frequency(Collection<?>, Object)
  static <T> Comparator<T> reverseOrder()
  static <T> Comparator<T> reverseOrder(Comparator<T>)

interface Comparator<T>
  abstract int compare(T, T)
  Comparator<T> reversed()
  Comparator<T> thenComparing(Comparator<? super T>)
  <U> Comparator<T> thenComparing(Function<? super T, ? extends U>)
  <U> Comparator<T> thenComparing(Function<? super T, ? extends U>, Comparator<? super U>)
  Comparator<T> thenComparingInt(ToIntFunction<? super T>)
  Comparator<T> thenComparingLong(ToLongFunction<? super T>)
  Comparator<T> thenComparingDouble(ToDoubleFunction<? super T>)
  static <T> Comparator<T> naturalOrder()
  static <T> Comparator<T> reverseOrder()
  static <T, U> Comparator<T> comparing(Function<? super T, ? extends U>)
  static <T, U> Comparator<T> comparing(Function<? super T, ? extends U>, Comparator<? super U>)
  static <T> Comparator<T> comparingInt(ToIntFunction<? super T>)
  static <T> Comparator<T> comparingLong(ToLongFunction<? super T>)
  static <T> Comparator<T> comparingDouble(ToDoubleFunction<? super T>)
  static <T> Comparator<T> nullsFirst(Comparator<? super T>)
  static <T> Comparator<T> nullsLast(Comparator<? super T>)

class Random implements Serializable
  new()
  new(long)
  int nextInt()
  int nextInt(int)
  int nextInt(int, int)
  long nextLong()
  double nextDouble()
  float nextFloat()
  boolean nextBoolean()
  double nextGaussian()
  void nextBytes(byte[])
  void setSeed(long)

final class UUID implements Serializable, Comparable<UUID>
  new(long, long)
  static UUID randomUUID()
  static UUID fromString(String)
  static UUID nameUUIDFromBytes(byte[])
  String toString()
  int compareTo(UUID)
  long getMostSignificantBits()
  long getLeastSignificantBits()

class Date implements Serializable, Cloneable, Comparable<Date>
  new()
  new(long)
  deprecated new(int, int, int)
  deprecated new(String)
  long getTime()
  void setTime(long)
  boolean before(Date)
  boolean after(Date)
  int compareTo(Date)
  java.time.Instant toInstant()
  deprecated int getYear()
  deprecated int getMonth()
  deprecated int getDate()
  deprecated int getDay()
  deprecated int getHours()
  deprecated int getMinutes()
  deprecated int getSeconds()
  static Date from(java.time.Instant)

abstract class Calendar implements Serializable, Cloneable, Comparable<Calendar>
  static Calendar getInstance()
  static Calendar getInstance(TimeZone)
  static Calendar getInstance(Locale)
  int get(int)
  void set(int, int)
  void set(int, int, int)
  void add(int, int)
  Date getTime()
  void setTime(Date)
  long getTimeInMillis()
  void setTimeInMillis(long)
  int compareTo(Calendar)

abstract class TimeZone implements Serializable, Cloneable
  static TimeZone getTimeZone(String)
  static TimeZone getDefault()
  String getID()

final class Locale implements Cloneable, Serializable
  static final Locale ROOT
  static final Locale ENGLISH
  static final Locale US
  static final Locale GERMAN
  static Locale getDefault()
  static Locale forLanguageTag(String)
  String getLanguage()
  String getCountry()
  String toLanguageTag()

final class StringJoiner
  new(CharSequence)
  new(CharSequence, CharSequence, CharSequence)
  StringJoiner add(CharSequence)
  StringJoiner setEmptyValue(CharSequence)
  int length()
  String toString()

final class Scanner implements Iterator<String>, java.io.Closeable
  new(java.io.InputStream)
  new(String)
  new(java.io.File)
  new(java.io.Reader)
  boolean hasNext()
  String next()
  boolean hasNextLine()
  String nextLine()
  boolean hasNextInt()
  int nextInt()
  long nextLong()
  double nextDouble()
  void close()

class EventObject implements Serializable
  new(Object)
  Object getSource()

interface EventListener

class ConcurrentModificationException extends RuntimeException
  new()
  new(String)

class NoSuchElementException extends RuntimeException
  new()
  new(String)
