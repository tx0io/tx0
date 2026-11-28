# Signatures of java.util.stream, java.nio.file, java.time and java.sql.
package java.util.stream
import java.util.Comparator
import java.util.Iterator
import java.util.List
import java.util.Map
import java.util.Optional
import java.util.OptionalDouble
import java.util.OptionalInt
import java.util.Set
import java.util.function.BiConsumer
import java.util.function.BiFunction
import java.util.function.BinaryOperator
import java.util.function.Consumer
import java.util.function.Function
import java.util.function.IntFunction
import java.util.function.Predicate
import java.util.function.Supplier
import java.util.function.ToDoubleFunction
import java.util.function.ToIntFunction
import java.util.function.ToLongFunction
import java.util.function.UnaryOperator

interface BaseStream<T, S> extends AutoCloseable
  abstract Iterator<T> iterator()
  abstract boolean isParallel()
  abstract void close()

interface Stream<T> extends BaseStream<T, Stream<T>>
  abstract Stream<T> filter(Predicate<? super T>)
  abstract <R> Stream<R> map(Function<? super T, ? extends R>)
  abstract IntStream mapToInt(ToIntFunction<? super T>)
  abstract LongStream mapToLong(ToLongFunction<? super T>)
  abstract DoubleStream mapToDouble(ToDoubleFunction<? super T>)
  abstract <R> Stream<R> flatMap(Function<? super T, ? extends Stream<? extends R>>)
  abstract Stream<T> distinct()
  abstract Stream<T> sorted()
  abstract Stream<T> sorted(Comparator<? super T>)
  abstract Stream<T> peek(Consumer<? super T>)
  abstract Stream<T> limit(long)
  abstract Stream<T> skip(long)
  abstract void forEach(Consumer<? super T>)
  abstract void forEachOrdered(Consumer<? super T>)
  abstract Object[] toArray()
  abstract <A> A[] toArray(IntFunction<A[]>)
  abstract T reduce(T, BinaryOperator<T>)
  abstract Optional<T> reduce(BinaryOperator<T>)
  abstract <U> U reduce(U, BiFunction<U, ? super T, U>, BinaryOperator<U>)
  abstract <R, A> R collect(Collector<? super T, A, R>)
  abstract <R> R collect(Supplier<R>, BiConsumer<R, ? super T>, BiConsumer<R, R>)
  List<T> toList()
  abstract Optional<T> min(Comparator<? super T>)
  abstract Optional<T> max(Comparator<? super T>)
  abstract long count()
  abstract boolean anyMatch(Predicate<? super T>)
  abstract boolean allMatch(Predicate<? super T>)
  abstract boolean noneMatch(Predicate<? super T>)
  abstract Optional<T> findFirst()
  abstract Optional<T> findAny()
  static <T> Stream<T> empty()
  static <T> Stream<T> of(T...)
  static <T> Stream<T> ofNullable(T)
  static <T> Stream<T> iterate(T, UnaryOperator<T>)
  static <T> Stream<T> generate(Supplier<? extends T>)
  static <T> Stream<T> concat(Stream<? extends T>, Stream<? extends T>)

interface IntStream extends BaseStream<Integer, IntStream>
  abstract int sum()
  abstract OptionalInt min()
  abstract OptionalInt max()
  abstract long count()
  abstract OptionalDouble average()
  abstract Stream<Integer> boxed()
  abstract int[] toArray()
  static IntStream range(int, int)
  static IntStream rangeClosed(int, int)
  static IntStream of(int...)

interface LongStream extends BaseStream<Long, LongStream>
  abstract long sum()
  abstract long count()
  abstract Stream<Long> boxed()
  abstract long[] toArray()

interface DoubleStream extends BaseStream<Double, DoubleStream>
  abstract double sum()
  abstract long count()
  abstract OptionalDouble average()
  abstract Stream<Double> boxed()
  abstract double[] toArray()

interface Collector<T, A, R>

package java.nio.file
import java.io.BufferedReader
import java.io.BufferedWriter
import java.io.File
import java.io.InputStream
import java.io.OutputStream
import java.nio.charset.Charset
import java.util.List
import java.util.stream.Stream

interface Path extends Comparable<Path>, Iterable<Path>
  abstract Path getFileName()
  abstract Path getParent()
  abstract Path getRoot()
  abstract boolean isAbsolute()
  abstract Path resolve(Path)
  Path resolve(String)
  abstract Path relativize(Path)
  abstract Path normalize()
  abstract Path toAbsolutePath()
  abstract boolean startsWith(Path)
  boolean startsWith(String)
  abstract boolean endsWith(Path)
  boolean endsWith(String)
  File toFile()
  abstract java.net.URI toUri()
  abstract int compareTo(Path)
  String toString()
  static Path of(String, String...)
  static Path of(java.net.URI)

final class Paths
  static Path get(String, String...)
  static Path get(java.net.URI)

final class Files
  static boolean exists(Path, LinkOption...)
  static boolean notExists(Path, LinkOption...)
  static boolean isDirectory(Path, LinkOption...)
  static boolean isRegularFile(Path, LinkOption...)
  static boolean isReadable(Path)
  static boolean isWritable(Path)
  static long size(Path)
  static Path createFile(Path, java.nio.file.attribute.FileAttribute<?>...)
  static Path createDirectory(Path, java.nio.file.attribute.FileAttribute<?>...)
  static Path createDirectories(Path, java.nio.file.attribute.FileAttribute<?>...)
  static Path createTempFile(String, String, java.nio.file.attribute.FileAttribute<?>...)
  static Path createTempFile(Path, String, String, java.nio.file.attribute.FileAttribute<?>...)
  static Path createTempDirectory(String, java.nio.file.attribute.FileAttribute<?>...)
  static Path createTempDirectory(Path, String, java.nio.file.attribute.FileAttribute<?>...)
  static void delete(Path)
  static boolean deleteIfExists(Path)
  static Path copy(Path, Path, CopyOption...)
  static long copy(InputStream, Path, CopyOption...)
  static long copy(Path, OutputStream)
  static Path move(Path, Path, CopyOption...)
  static byte[] readAllBytes(Path)
  static String readString(Path)
  static String readString(Path, Charset)
  static List<String> readAllLines(Path)
  static List<String> readAllLines(Path, Charset)
  static Stream<String> lines(Path)
  static Stream<String> lines(Path, Charset)
  static Stream<Path> list(Path)
  static Stream<Path> walk(Path, FileVisitOption...)
  static Stream<Path> walk(Path, int, FileVisitOption...)
  static Path write(Path, byte[], OpenOption...)
  static Path write(Path, Iterable<? extends CharSequence>, OpenOption...)
  static Path write(Path, Iterable<? extends CharSequence>, Charset, OpenOption...)
  static Path writeString(Path, CharSequence, OpenOption...)
  static Path writeString(Path, CharSequence, Charset, OpenOption...)
  static BufferedReader newBufferedReader(Path)
  static BufferedReader newBufferedReader(Path, Charset)
  static BufferedWriter newBufferedWriter(Path, OpenOption...)
  static BufferedWriter newBufferedWriter(Path, Charset, OpenOption...)
  static InputStream newInputStream(Path, OpenOption...)
  static OutputStream newOutputStream(Path, OpenOption...)

interface OpenOption

interface CopyOption

enum LinkOption implements OpenOption, CopyOption
  NOFOLLOW_LINKS

enum FileVisitOption
  FOLLOW_LINKS

enum StandardOpenOption implements OpenOption
  READ
  WRITE
  APPEND
  TRUNCATE_EXISTING
  CREATE
  CREATE_NEW
  DELETE_ON_CLOSE

package java.time
import java.io.Serializable
import java.time.temporal.ChronoUnit
import java.time.temporal.Temporal
import java.time.temporal.TemporalUnit

final class Instant implements Temporal, java.time.temporal.TemporalAdjuster, Comparable<Instant>, Serializable
  static Instant now()
  static Instant ofEpochMilli(long)
  static Instant ofEpochSecond(long)
  static Instant parse(CharSequence)
  long toEpochMilli()
  long getEpochSecond()
  Instant plus(Duration)
  Instant plusMillis(long)
  Instant plusSeconds(long)
  Instant minus(Duration)
  Instant minusMillis(long)
  Instant minusSeconds(long)
  boolean isBefore(Instant)
  boolean isAfter(Instant)
  int compareTo(Instant)

final class Duration implements java.time.temporal.TemporalAmount, Comparable<Duration>, Serializable
  static final Duration ZERO
  static Duration ofMillis(long)
  static Duration ofSeconds(long)
  static Duration ofSeconds(long, long)
  static Duration ofMinutes(long)
  static Duration ofHours(long)
  static Duration ofDays(long)
  static Duration ofNanos(long)
  static Duration between(Temporal, Temporal)
  static Duration parse(CharSequence)
  long toMillis()
  long toSeconds()
  long getSeconds()
  long toNanos()
  long toMinutes()
  long toHours()
  long toDays()
  boolean isNegative()
  boolean isZero()
  Duration plus(Duration)
  Duration minus(Duration)
  Duration multipliedBy(long)
  int compareTo(Duration)

final class LocalDate implements Temporal, java.time.temporal.TemporalAdjuster, java.time.chrono.ChronoLocalDate, Serializable
  static LocalDate now()
  static LocalDate of(int, int, int)
  static LocalDate parse(CharSequence)
  int getYear()
  int getMonthValue()
  int getDayOfMonth()
  LocalDate plusDays(long)
  LocalDate minusDays(long)
  LocalDate plusMonths(long)
  LocalDate plusYears(long)
  boolean isBefore(LocalDate)
  boolean isAfter(LocalDate)
  LocalDateTime atStartOfDay()
  int compareTo(LocalDate)

final class LocalDateTime implements Temporal, java.time.temporal.TemporalAdjuster, java.time.chrono.ChronoLocalDateTime<LocalDate>, Serializable
  static LocalDateTime now()
  static LocalDateTime of(int, int, int, int, int)
  static LocalDateTime of(int, int, int, int, int, int)
  static LocalDateTime parse(CharSequence)
  LocalDate toLocalDate()
  LocalTime toLocalTime()
  LocalDateTime plusDays(long)
  LocalDateTime plusHours(long)
  LocalDateTime plusMinutes(long)
  LocalDateTime plusSeconds(long)
  LocalDateTime minusDays(long)
  boolean isBefore(LocalDateTime)
  boolean isAfter(LocalDateTime)
  ZonedDateTime atZone(ZoneId)
  int compareTo(LocalDateTime)

final class LocalTime implements Temporal, java.time.temporal.TemporalAdjuster, Comparable<LocalTime>, Serializable
  static LocalTime now()
  static LocalTime of(int, int)
  static LocalTime of(int, int, int)
  static LocalTime parse(CharSequence)
  int getHour()
  int getMinute()
  int compareTo(LocalTime)

final class ZonedDateTime implements Temporal, java.time.chrono.ChronoZonedDateTime<LocalDate>, Serializable
  static ZonedDateTime now()
  static ZonedDateTime now(ZoneId)
  Instant toInstant()
  LocalDateTime toLocalDateTime()
  LocalDate toLocalDate()

abstract class ZoneId implements Serializable
  static ZoneId of(String)
  static ZoneId systemDefault()
  String getId()

final class ZoneOffset extends ZoneId implements java.time.temporal.TemporalAccessor, java.time.temporal.TemporalAdjuster, Comparable<ZoneOffset>, Serializable
  static final ZoneOffset UTC
  int compareTo(ZoneOffset)

abstract class Clock
  static Clock systemUTC()
  static Clock systemDefaultZone()
  Instant instant()
  long millis()

package java.time.temporal

interface TemporalAccessor

interface Temporal extends TemporalAccessor

interface TemporalAdjuster

interface TemporalAmount

interface TemporalUnit

enum ChronoUnit implements TemporalUnit
  NANOS
  MICROS
  MILLIS
  SECONDS
  MINUTES
  HOURS
  HALF_DAYS
  DAYS
  WEEKS
  MONTHS
  YEARS
  DECADES
  CENTURIES
  MILLENNIA
  ERAS
  FOREVER

package java.time.chrono
import java.time.temporal.Temporal
import java.time.temporal.TemporalAdjuster

interface ChronoLocalDate extends Temporal, TemporalAdjuster, Comparable<ChronoLocalDate>

interface ChronoLocalDateTime<D extends ChronoLocalDate> extends Temporal, TemporalAdjuster, Comparable<ChronoLocalDateTime<?>>

interface ChronoZonedDateTime<D extends ChronoLocalDate> extends Temporal, Comparable<ChronoZonedDateTime<?>>

package java.sql
import java.math.BigDecimal

interface Wrapper

interface Connection extends Wrapper, AutoCloseable
  abstract Statement createStatement()
  abstract PreparedStatement prepareStatement(String)
  abstract PreparedStatement prepareStatement(String, int)
  abstract PreparedStatement prepareStatement(String, int, int)
  abstract PreparedStatement prepareStatement(String, int[])
  abstract PreparedStatement prepareStatement(String, String[])
  abstract PreparedStatement prepareStatement(String, int, int, int)
  abstract CallableStatement prepareCall(String)
  abstract void setAutoCommit(boolean)
  abstract boolean getAutoCommit()
  abstract void commit()
  abstract void rollback()
  abstract void close()
  abstract boolean isClosed()

interface Statement extends Wrapper, AutoCloseable
  abstract ResultSet executeQuery(String)
  abstract int executeUpdate(String)
  abstract boolean execute(String)
  abstract void addBatch(String)
  abstract int[] executeBatch()
  abstract void close()
  abstract ResultSet getResultSet()

interface PreparedStatement extends Statement
  abstract ResultSet executeQuery()
  abstract int executeUpdate()
  abstract boolean execute()
  abstract void addBatch()
  abstract void setString(int, String)
  abstract void setInt(int, int)
  abstract void setLong(int, long)
  abstract void setDouble(int, double)
  abstract void setBoolean(int, boolean)
  abstract void setObject(int, Object)
  abstract void setNull(int, int)
  abstract void setTimestamp(int, Timestamp)
  abstract void setDate(int, Date)
  abstract void setBigDecimal(int, BigDecimal)
  abstract void setBytes(int, byte[])

interface CallableStatement extends PreparedStatement

interface ResultSet extends Wrapper, AutoCloseable
  abstract boolean next()
  abstract void close()
  abstract boolean wasNull()
  abstract String getString(int)
  abstract String getString(String)
  abstract int getInt(int)
  abstract int getInt(String)
  abstract long getLong(int)
  abstract long getLong(String)
  abstract double getDouble(int)
  abstract double getDouble(String)
  abstract boolean getBoolean(int)
  abstract boolean getBoolean(String)
  abstract Object getObject(int)
  abstract Object getObject(String)
  abstract Timestamp getTimestamp(int)
  abstract Timestamp getTimestamp(String)
  abstract Date getDate(int)
  abstract Date getDate(String)
  abstract BigDecimal getBigDecimal(int)
  abstract BigDecimal getBigDecimal(String)
  abstract byte[] getBytes(int)
  abstract byte[] getBytes(String)

class Date extends java.util.Date
  new(long)
  java.time.LocalDate toLocalDate()
  static Date valueOf(String)
  static Date valueOf(java.time.LocalDate)

class Timestamp extends java.util.Date
  new(long)
  java.time.LocalDateTime toLocalDateTime()
  java.time.Instant toInstant()
  static Timestamp valueOf(String)
  static Timestamp valueOf(java.time.LocalDateTime)
  static Timestamp from(java.time.Instant)

class SQLException extends Exception implements Iterable<Throwable>
  new()
  new(String)
  new(String, String)
  new(String, Throwable)
  new(Throwable)
  String getSQLState()
  int getErrorCode()

package java.math
import java.io.Serializable

class BigDecimal extends Number implements Comparable<BigDecimal>
  static final BigDecimal ZERO
  static final BigDecimal ONE
  static final BigDecimal TEN
  new(String)
  new(double)
  new(int)
  new(long)
  new(BigInteger)
  new(char[])
  BigDecimal add(BigDecimal)
  BigDecimal subtract(BigDecimal)
  BigDecimal multiply(BigDecimal)
  BigDecimal divide(BigDecimal)
  BigDecimal divide(BigDecimal, int)
  BigDecimal divide(BigDecimal, RoundingMode)
  BigDecimal divide(BigDecimal, int, RoundingMode)
  BigDecimal divide(BigDecimal, int, int)
  BigDecimal negate()
  BigDecimal abs()
  BigDecimal setScale(int)
  BigDecimal setScale(int, RoundingMode)
  BigDecimal setScale(int, int)
  int scale()
  int signum()
  int compareTo(BigDecimal)
  int intValue()
  long longValue()
  float floatValue()
  double doubleValue()
  String toPlainString()
  static BigDecimal valueOf(long)
  static BigDecimal valueOf(double)
  static BigDecimal valueOf(long, int)

class BigInteger extends Number implements Comparable<BigInteger>
  static final BigInteger ZERO
  static final BigInteger ONE
  static final BigInteger TEN
  new(String)
  new(String, int)
  new(byte[])
  BigInteger add(BigInteger)
  BigInteger subtract(BigInteger)
  BigInteger multiply(BigInteger)
  BigInteger divide(BigInteger)
  BigInteger mod(BigInteger)
  BigInteger pow(int)
  int compareTo(BigInteger)
  int intValue()
  long longValue()
  float floatValue()
  double doubleValue()
  static BigInteger valueOf(long)

enum RoundingMode
  UP
  DOWN
  CEILING
  FLOOR
  HALF_UP
  HALF_DOWN
  HALF_EVEN
  UNNECESSARY
