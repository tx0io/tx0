# Signatures of java.lang: supertypes and the members the rules type, each name with all
# its overloads. See crates/project/src/java/jdk.rs for the format.
package java.lang
import java.io.Serializable
import java.util.Iterator
import java.util.Locale
import java.util.function.Consumer
import java.util.function.Supplier
import java.util.stream.IntStream

class Object
  new()
  boolean equals(Object)
  int hashCode()
  String toString()
  final Class<?> getClass()
  final void notify()
  final void notifyAll()
  final void wait()
  final void wait(long)
  final void wait(long, int)

interface CharSequence
  int length()
  char charAt(int)
  CharSequence subSequence(int, int)
  String toString()
  boolean isEmpty()
  IntStream chars()

interface Comparable<T>
  abstract int compareTo(T)

interface Iterable<T>
  abstract Iterator<T> iterator()
  void forEach(Consumer<? super T>)

interface AutoCloseable
  abstract void close()

interface Cloneable

interface Runnable
  abstract void run()

interface Readable

interface Appendable
  abstract Appendable append(CharSequence)
  abstract Appendable append(CharSequence, int, int)
  abstract Appendable append(char)

final class String implements Serializable, Comparable<String>, CharSequence, java.lang.constant.Constable, java.lang.constant.ConstantDesc
  new()
  new(String)
  new(char[])
  new(char[], int, int)
  new(byte[])
  new(byte[], String)
  new(byte[], java.nio.charset.Charset)
  new(byte[], int, int)
  new(StringBuilder)
  new(StringBuffer)
  int length()
  boolean isEmpty()
  boolean isBlank()
  char charAt(int)
  boolean equals(Object)
  boolean equalsIgnoreCase(String)
  int compareTo(String)
  int compareToIgnoreCase(String)
  int hashCode()
  int indexOf(int)
  int indexOf(int, int)
  int indexOf(String)
  int indexOf(String, int)
  int lastIndexOf(int)
  int lastIndexOf(int, int)
  int lastIndexOf(String)
  int lastIndexOf(String, int)
  String substring(int)
  String substring(int, int)
  CharSequence subSequence(int, int)
  String concat(String)
  String replace(char, char)
  String replace(CharSequence, CharSequence)
  String replaceAll(String, String)
  String replaceFirst(String, String)
  boolean matches(String)
  boolean contains(CharSequence)
  boolean startsWith(String)
  boolean startsWith(String, int)
  boolean endsWith(String)
  String[] split(String)
  String[] split(String, int)
  String toLowerCase()
  String toLowerCase(Locale)
  String toUpperCase()
  String toUpperCase(Locale)
  String trim()
  String strip()
  String stripLeading()
  String stripTrailing()
  char[] toCharArray()
  byte[] getBytes()
  byte[] getBytes(String)
  byte[] getBytes(java.nio.charset.Charset)
  String intern()
  String repeat(int)
  String toString()
  IntStream chars()
  java.util.stream.Stream<String> lines()
  String formatted(Object...)
  static String valueOf(Object)
  static String valueOf(char[])
  static String valueOf(boolean)
  static String valueOf(char)
  static String valueOf(int)
  static String valueOf(long)
  static String valueOf(float)
  static String valueOf(double)
  static String format(String, Object...)
  static String format(Locale, String, Object...)
  static String join(CharSequence, CharSequence...)
  static String join(CharSequence, Iterable<? extends CharSequence>)

abstract class Number implements Serializable
  new()
  abstract int intValue()
  abstract long longValue()
  abstract float floatValue()
  abstract double doubleValue()
  byte byteValue()
  short shortValue()

final class Integer extends Number implements Comparable<Integer>, java.lang.constant.Constable, java.lang.constant.ConstantDesc
  static final int MAX_VALUE
  static final int MIN_VALUE
  deprecated new(int)
  deprecated new(String)
  int intValue()
  long longValue()
  double doubleValue()
  float floatValue()
  int compareTo(Integer)
  boolean equals(Object)
  int hashCode()
  String toString()
  static Integer valueOf(int)
  static Integer valueOf(String)
  static Integer valueOf(String, int)
  static int parseInt(String)
  static int parseInt(String, int)
  static int compare(int, int)
  static String toString(int)
  static String toString(int, int)
  static String toHexString(int)
  static String toBinaryString(int)
  static int max(int, int)
  static int min(int, int)
  static int sum(int, int)
  static int signum(int)
  static int bitCount(int)
  static int hashCode(int)

final class Long extends Number implements Comparable<Long>, java.lang.constant.Constable, java.lang.constant.ConstantDesc
  static final long MAX_VALUE
  static final long MIN_VALUE
  deprecated new(long)
  deprecated new(String)
  int intValue()
  long longValue()
  double doubleValue()
  float floatValue()
  int compareTo(Long)
  boolean equals(Object)
  int hashCode()
  String toString()
  static Long valueOf(long)
  static Long valueOf(String)
  static Long valueOf(String, int)
  static long parseLong(String)
  static long parseLong(String, int)
  static int compare(long, long)
  static String toString(long)
  static String toString(long, int)
  static String toHexString(long)
  static long max(long, long)
  static long min(long, long)
  static long sum(long, long)
  static int signum(long)
  static int hashCode(long)

final class Short extends Number implements Comparable<Short>, java.lang.constant.Constable
  static final short MAX_VALUE
  static final short MIN_VALUE
  deprecated new(short)
  short shortValue()
  int intValue()
  long longValue()
  double doubleValue()
  float floatValue()
  int compareTo(Short)
  static Short valueOf(short)
  static Short valueOf(String)
  static short parseShort(String)
  static int compare(short, short)

final class Byte extends Number implements Comparable<Byte>, java.lang.constant.Constable
  static final byte MAX_VALUE
  static final byte MIN_VALUE
  deprecated new(byte)
  byte byteValue()
  int intValue()
  long longValue()
  double doubleValue()
  float floatValue()
  int compareTo(Byte)
  static Byte valueOf(byte)
  static Byte valueOf(String)
  static byte parseByte(String)
  static int compare(byte, byte)

final class Double extends Number implements Comparable<Double>, java.lang.constant.Constable, java.lang.constant.ConstantDesc
  static final double MAX_VALUE
  static final double MIN_VALUE
  static final double NaN
  static final double POSITIVE_INFINITY
  static final double NEGATIVE_INFINITY
  deprecated new(double)
  deprecated new(String)
  int intValue()
  long longValue()
  double doubleValue()
  float floatValue()
  boolean isNaN()
  boolean isInfinite()
  int compareTo(Double)
  static Double valueOf(double)
  static Double valueOf(String)
  static double parseDouble(String)
  static int compare(double, double)
  static boolean isNaN(double)
  static boolean isInfinite(double)
  static boolean isFinite(double)
  static String toString(double)
  static double max(double, double)
  static double min(double, double)
  static double sum(double, double)

final class Float extends Number implements Comparable<Float>, java.lang.constant.Constable, java.lang.constant.ConstantDesc
  static final float MAX_VALUE
  static final float MIN_VALUE
  static final float NaN
  deprecated new(float)
  deprecated new(double)
  deprecated new(String)
  int intValue()
  long longValue()
  double doubleValue()
  float floatValue()
  boolean isNaN()
  int compareTo(Float)
  static Float valueOf(float)
  static Float valueOf(String)
  static float parseFloat(String)
  static int compare(float, float)
  static boolean isNaN(float)

final class Character implements Serializable, Comparable<Character>, java.lang.constant.Constable
  deprecated new(char)
  char charValue()
  int compareTo(Character)
  static Character valueOf(char)
  static boolean isDigit(char)
  static boolean isDigit(int)
  static boolean isLetter(char)
  static boolean isLetter(int)
  static boolean isLetterOrDigit(char)
  static boolean isLetterOrDigit(int)
  static boolean isWhitespace(char)
  static boolean isWhitespace(int)
  static boolean isUpperCase(char)
  static boolean isUpperCase(int)
  static boolean isLowerCase(char)
  static boolean isLowerCase(int)
  static char toUpperCase(char)
  static int toUpperCase(int)
  static char toLowerCase(char)
  static int toLowerCase(int)
  static int compare(char, char)
  static String toString(char)
  static String toString(int)

final class Boolean implements Serializable, Comparable<Boolean>, java.lang.constant.Constable
  static final Boolean TRUE
  static final Boolean FALSE
  deprecated new(boolean)
  deprecated new(String)
  boolean booleanValue()
  int compareTo(Boolean)
  static Boolean valueOf(boolean)
  static Boolean valueOf(String)
  static boolean parseBoolean(String)
  static int compare(boolean, boolean)
  static String toString(boolean)

final class Void

final class Math
  static final double PI
  static final double E
  static int abs(int)
  static long abs(long)
  static float abs(float)
  static double abs(double)
  static int max(int, int)
  static long max(long, long)
  static float max(float, float)
  static double max(double, double)
  static int min(int, int)
  static long min(long, long)
  static float min(float, float)
  static double min(double, double)
  static double sqrt(double)
  static double pow(double, double)
  static double floor(double)
  static double ceil(double)
  static long round(double)
  static int round(float)
  static double random()
  static double log(double)
  static double log10(double)
  static double exp(double)
  static double sin(double)
  static double cos(double)
  static double tan(double)
  static double signum(double)
  static float signum(float)
  static int floorDiv(int, int)
  static long floorDiv(long, long)
  static long floorDiv(long, int)
  static int floorMod(int, int)
  static long floorMod(long, long)
  static int floorMod(long, int)
  static int addExact(int, int)
  static long addExact(long, long)
  static int multiplyExact(int, int)
  static long multiplyExact(long, long)
  static long multiplyExact(long, int)
  static int toIntExact(long)

final class System
  static final java.io.PrintStream out
  static final java.io.PrintStream err
  static final java.io.InputStream in
  static long currentTimeMillis()
  static long nanoTime()
  static String getProperty(String)
  static String getProperty(String, String)
  static String getenv(String)
  static java.util.Map<String, String> getenv()
  static void exit(int)
  static void gc()
  static void arraycopy(Object, int, Object, int, int)
  static int identityHashCode(Object)
  static String lineSeparator()

abstract class AbstractStringBuilder implements Appendable, CharSequence
  int length()
  char charAt(int)
  CharSequence subSequence(int, int)
  String toString()

final class StringBuilder extends AbstractStringBuilder implements Serializable, Comparable<StringBuilder>
  new()
  new(int)
  new(String)
  new(CharSequence)
  StringBuilder append(Object)
  StringBuilder append(String)
  StringBuilder append(StringBuffer)
  StringBuilder append(CharSequence)
  StringBuilder append(CharSequence, int, int)
  StringBuilder append(char[])
  StringBuilder append(char[], int, int)
  StringBuilder append(boolean)
  StringBuilder append(char)
  StringBuilder append(int)
  StringBuilder append(long)
  StringBuilder append(float)
  StringBuilder append(double)
  StringBuilder insert(int, String)
  StringBuilder insert(int, char)
  StringBuilder insert(int, Object)
  StringBuilder insert(int, int)
  StringBuilder insert(int, long)
  StringBuilder insert(int, boolean)
  StringBuilder insert(int, double)
  StringBuilder insert(int, float)
  StringBuilder insert(int, char[])
  StringBuilder insert(int, CharSequence)
  StringBuilder reverse()
  StringBuilder delete(int, int)
  StringBuilder deleteCharAt(int)
  StringBuilder replace(int, int, String)
  void setLength(int)
  void setCharAt(int, char)
  int indexOf(String)
  int indexOf(String, int)
  int lastIndexOf(String)
  String substring(int)
  String substring(int, int)
  int compareTo(StringBuilder)
  String toString()
  boolean isEmpty()

final class StringBuffer extends AbstractStringBuilder implements Serializable, Comparable<StringBuffer>
  new()
  new(int)
  new(String)
  StringBuffer append(Object)
  StringBuffer append(String)
  StringBuffer append(StringBuffer)
  StringBuffer append(CharSequence)
  StringBuffer append(CharSequence, int, int)
  StringBuffer append(char[])
  StringBuffer append(char[], int, int)
  StringBuffer append(boolean)
  StringBuffer append(char)
  StringBuffer append(int)
  StringBuffer append(long)
  StringBuffer append(float)
  StringBuffer append(double)
  StringBuffer reverse()
  String toString()
  int compareTo(StringBuffer)
  boolean isEmpty()

class Thread implements Runnable
  new()
  new(Runnable)
  new(Runnable, String)
  new(String)
  new(ThreadGroup, Runnable)
  new(ThreadGroup, Runnable, String)
  new(ThreadGroup, Runnable, String, long)
  new(ThreadGroup, String)
  void run()
  void start()
  void interrupt()
  boolean isInterrupted()
  boolean isAlive()
  boolean isDaemon()
  void setDaemon(boolean)
  String getName()
  void setName(String)
  int getPriority()
  void setPriority(int)
  void join()
  void join(long)
  long getId()
  ClassLoader getContextClassLoader()
  void setContextClassLoader(ClassLoader)
  deprecated void stop()
  deprecated void suspend()
  deprecated void resume()
  static Thread currentThread()
  static void sleep(long)
  static void sleep(long, int)
  static boolean interrupted()
  static void yield()
  static void onSpinWait()

class ThreadGroup

class Throwable implements Serializable
  new()
  new(String)
  new(String, Throwable)
  new(Throwable)
  String getMessage()
  String getLocalizedMessage()
  Throwable getCause()
  Throwable initCause(Throwable)
  void printStackTrace()
  void printStackTrace(java.io.PrintStream)
  void printStackTrace(java.io.PrintWriter)
  StackTraceElement[] getStackTrace()
  void setStackTrace(StackTraceElement[])
  final void addSuppressed(Throwable)
  final Throwable[] getSuppressed()
  Throwable fillInStackTrace()
  String toString()

final class StackTraceElement implements Serializable

class Exception extends Throwable
  new()
  new(String)
  new(String, Throwable)
  new(Throwable)

class RuntimeException extends Exception
  new()
  new(String)
  new(String, Throwable)
  new(Throwable)

class Error extends Throwable
  new()
  new(String)
  new(String, Throwable)
  new(Throwable)

class IllegalArgumentException extends RuntimeException
  new()
  new(String)
  new(String, Throwable)
  new(Throwable)

class IllegalStateException extends RuntimeException
  new()
  new(String)
  new(String, Throwable)
  new(Throwable)

class NullPointerException extends RuntimeException
  new()
  new(String)

class UnsupportedOperationException extends RuntimeException
  new()
  new(String)
  new(String, Throwable)
  new(Throwable)

class IndexOutOfBoundsException extends RuntimeException
  new()
  new(String)
  new(int)

class ArithmeticException extends RuntimeException
  new()
  new(String)

class ClassCastException extends RuntimeException
  new()
  new(String)

class NumberFormatException extends IllegalArgumentException
  new()
  new(String)

class InterruptedException extends Exception
  new()
  new(String)

class CloneNotSupportedException extends Exception
  new()
  new(String)

class ReflectiveOperationException extends Exception
  new()
  new(String)
  new(String, Throwable)
  new(Throwable)

class ClassNotFoundException extends ReflectiveOperationException
  new()
  new(String)
  new(String, Throwable)

class AssertionError extends Error
  new()
  new(Object)
  new(boolean)
  new(char)
  new(int)
  new(long)
  new(float)
  new(double)
  new(String, Throwable)

final class Class<T> implements Serializable, java.lang.reflect.GenericDeclaration, java.lang.reflect.Type, java.lang.reflect.AnnotatedElement, java.lang.invoke.TypeDescriptor.OfField<Class<?>>, java.lang.constant.Constable
  String getName()
  String getSimpleName()
  String getCanonicalName()
  String getTypeName()
  boolean isInstance(Object)
  boolean isAssignableFrom(Class<?>)
  boolean isInterface()
  boolean isArray()
  boolean isEnum()
  boolean isPrimitive()
  T cast(Object)
  Class<? super T> getSuperclass()
  ClassLoader getClassLoader()
  T[] getEnumConstants()
  deprecated T newInstance()
  static Class<?> forName(String)

abstract class ClassLoader
  Class<?> loadClass(String)
  java.net.URL getResource(String)
  java.io.InputStream getResourceAsStream(String)
  static ClassLoader getSystemClassLoader()

abstract class Enum<E extends Enum<E>> implements java.lang.constant.Constable, Comparable<E>, Serializable
  final String name()
  final int ordinal()
  final int compareTo(E)
  final boolean equals(Object)
  final int hashCode()
  String toString()
  final Class<E> getDeclaringClass()

abstract class Record
  abstract boolean equals(Object)
  abstract int hashCode()
  abstract String toString()

class ThreadLocal<T>
  new()
  T get()
  void set(T)
  void remove()
  static <S> ThreadLocal<S> withInitial(Supplier<? extends S>)

class InheritableThreadLocal<T> extends ThreadLocal<T>
  new()

class Runtime
  static Runtime getRuntime()
  Process exec(String)
  Process exec(String[])
  int availableProcessors()
  long freeMemory()
  long totalMemory()
  long maxMemory()
  void gc()
  void addShutdownHook(Thread)

abstract class Process
  java.io.InputStream getInputStream()
  java.io.OutputStream getOutputStream()
  java.io.InputStream getErrorStream()
  int waitFor()
  int exitValue()
  void destroy()

final class ProcessBuilder
  new(String...)
  new(java.util.List<String>)
  Process start()

# Interfaces that classes above implement, without members.
package java.lang.constant

interface Constable

interface ConstantDesc

package java.lang.reflect

interface AnnotatedElement

interface GenericDeclaration extends AnnotatedElement

interface Type

package java.lang.invoke

interface TypeDescriptor

interface TypeDescriptor.OfField<F extends TypeDescriptor.OfField<F>> extends TypeDescriptor
