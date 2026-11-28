# Signatures of java.io.
package java.io
import java.nio.charset.Charset
import java.nio.file.Path
import java.util.stream.Stream

interface Serializable

interface Externalizable extends Serializable
  abstract void writeExternal(ObjectOutput)
  abstract void readExternal(ObjectInput)

interface Closeable extends AutoCloseable
  abstract void close()

interface Flushable
  abstract void flush()

interface DataOutput
  abstract void write(int)
  abstract void write(byte[])
  abstract void write(byte[], int, int)
  abstract void writeBoolean(boolean)
  abstract void writeByte(int)
  abstract void writeShort(int)
  abstract void writeChar(int)
  abstract void writeInt(int)
  abstract void writeLong(long)
  abstract void writeFloat(float)
  abstract void writeDouble(double)
  abstract void writeBytes(String)
  abstract void writeChars(String)
  abstract void writeUTF(String)

interface DataInput
  abstract void readFully(byte[])
  abstract void readFully(byte[], int, int)
  abstract int skipBytes(int)
  abstract boolean readBoolean()
  abstract byte readByte()
  abstract int readUnsignedByte()
  abstract short readShort()
  abstract int readUnsignedShort()
  abstract char readChar()
  abstract int readInt()
  abstract long readLong()
  abstract float readFloat()
  abstract double readDouble()
  abstract String readLine()
  abstract String readUTF()

interface ObjectOutput extends DataOutput, AutoCloseable
  abstract void writeObject(Object)
  abstract void write(int)
  abstract void write(byte[])
  abstract void write(byte[], int, int)
  abstract void flush()
  abstract void close()

interface ObjectInput extends DataInput, AutoCloseable
  abstract Object readObject()
  abstract int read()
  abstract int read(byte[])
  abstract int read(byte[], int, int)
  abstract long skip(long)
  abstract int available()
  abstract void close()

abstract class OutputStream implements Closeable, Flushable
  new()
  abstract void write(int)
  void write(byte[])
  void write(byte[], int, int)
  void flush()
  void close()
  static OutputStream nullOutputStream()

abstract class InputStream implements Closeable
  new()
  abstract int read()
  int read(byte[])
  int read(byte[], int, int)
  byte[] readAllBytes()
  byte[] readNBytes(int)
  int readNBytes(byte[], int, int)
  long skip(long)
  int available()
  void close()
  void mark(int)
  void reset()
  boolean markSupported()
  long transferTo(OutputStream)
  static InputStream nullInputStream()

class FilterOutputStream extends OutputStream
  new(OutputStream)
  void write(int)
  void write(byte[])
  void write(byte[], int, int)
  void flush()
  void close()

class FilterInputStream extends InputStream
  int read()
  int read(byte[])
  int read(byte[], int, int)
  long skip(long)
  int available()
  void close()

class BufferedOutputStream extends FilterOutputStream
  new(OutputStream)
  new(OutputStream, int)

class BufferedInputStream extends FilterInputStream
  new(InputStream)
  new(InputStream, int)

class DataOutputStream extends FilterOutputStream implements DataOutput
  new(OutputStream)

class DataInputStream extends FilterInputStream implements DataInput
  new(InputStream)

class ByteArrayOutputStream extends OutputStream
  new()
  new(int)
  void write(int)
  void write(byte[], int, int)
  void writeBytes(byte[])
  void writeTo(OutputStream)
  byte[] toByteArray()
  int size()
  void reset()
  String toString()
  String toString(String)
  String toString(Charset)

class ByteArrayInputStream extends InputStream
  new(byte[])
  new(byte[], int, int)

class FileOutputStream extends OutputStream
  new(String)
  new(String, boolean)
  new(File)
  new(File, boolean)
  new(FileDescriptor)

class FileInputStream extends InputStream
  new(String)
  new(File)
  new(FileDescriptor)

final class FileDescriptor

class PrintStream extends FilterOutputStream implements Appendable, Closeable
  new(OutputStream)
  new(OutputStream, boolean)
  new(OutputStream, boolean, String)
  new(OutputStream, boolean, Charset)
  new(String)
  new(String, String)
  new(String, Charset)
  new(File)
  new(File, String)
  new(File, Charset)
  void print(boolean)
  void print(char)
  void print(int)
  void print(long)
  void print(float)
  void print(double)
  void print(char[])
  void print(String)
  void print(Object)
  void println()
  void println(boolean)
  void println(char)
  void println(int)
  void println(long)
  void println(float)
  void println(double)
  void println(char[])
  void println(String)
  void println(Object)
  PrintStream printf(String, Object...)
  PrintStream printf(java.util.Locale, String, Object...)
  PrintStream format(String, Object...)
  PrintStream format(java.util.Locale, String, Object...)

class ObjectOutputStream extends OutputStream implements ObjectOutput
  new(OutputStream)
  final void writeObject(Object)
  void writeUnshared(Object)
  void defaultWriteObject()
  void reset()
  void flush()
  void close()

class ObjectInputStream extends InputStream implements ObjectInput
  new(InputStream)
  final Object readObject()
  Object readUnshared()
  void defaultReadObject()
  void close()

abstract class Reader implements Readable, Closeable
  int read()
  int read(char[])
  abstract int read(char[], int, int)
  int read(java.nio.CharBuffer)
  long skip(long)
  boolean ready()
  abstract void close()
  long transferTo(Writer)

abstract class Writer implements Appendable, Closeable, Flushable
  void write(int)
  void write(char[])
  abstract void write(char[], int, int)
  void write(String)
  void write(String, int, int)
  Writer append(CharSequence)
  Writer append(CharSequence, int, int)
  Writer append(char)
  abstract void flush()
  abstract void close()

class BufferedReader extends Reader
  new(Reader)
  new(Reader, int)
  String readLine()
  Stream<String> lines()
  int read()
  int read(char[], int, int)
  void close()

class BufferedWriter extends Writer
  new(Writer)
  new(Writer, int)
  void newLine()
  void write(int)
  void write(char[], int, int)
  void write(String, int, int)
  void flush()
  void close()

class InputStreamReader extends Reader
  new(InputStream)
  new(InputStream, String)
  new(InputStream, Charset)

class OutputStreamWriter extends Writer
  new(OutputStream)
  new(OutputStream, String)
  new(OutputStream, Charset)

class StringWriter extends Writer
  new()
  new(int)
  String toString()
  StringBuffer getBuffer()

class StringReader extends Reader
  new(String)

class PrintWriter extends Writer
  new(Writer)
  new(Writer, boolean)
  new(OutputStream)
  new(OutputStream, boolean)
  new(String)
  new(File)
  void print(String)
  void print(Object)
  void print(int)
  void print(long)
  void print(char)
  void print(boolean)
  void print(double)
  void print(float)
  void print(char[])
  void println()
  void println(String)
  void println(Object)
  void println(int)
  void println(long)
  void println(char)
  void println(boolean)
  void println(double)
  void println(float)
  void println(char[])
  PrintWriter printf(String, Object...)
  PrintWriter format(String, Object...)

class FileReader extends InputStreamReader
  new(String)
  new(File)
  new(String, Charset)
  new(File, Charset)

class FileWriter extends OutputStreamWriter
  new(String)
  new(String, boolean)
  new(File)
  new(File, boolean)

class File implements Serializable, Comparable<File>
  new(String)
  new(String, String)
  new(File, String)
  new(java.net.URI)
  String getName()
  String getPath()
  String getAbsolutePath()
  File getAbsoluteFile()
  String getCanonicalPath()
  File getCanonicalFile()
  String getParent()
  File getParentFile()
  boolean exists()
  boolean isFile()
  boolean isDirectory()
  boolean canRead()
  boolean canWrite()
  boolean delete()
  void deleteOnExit()
  boolean mkdir()
  boolean mkdirs()
  boolean createNewFile()
  boolean renameTo(File)
  long length()
  long lastModified()
  String[] list()
  File[] listFiles()
  Path toPath()
  java.net.URI toURI()
  int compareTo(File)
  static File createTempFile(String, String)
  static File createTempFile(String, String, File)

class IOException extends Exception
  new()
  new(String)
  new(String, Throwable)
  new(Throwable)

class FileNotFoundException extends IOException
  new()
  new(String)

class UncheckedIOException extends RuntimeException
  new(String, IOException)
  new(IOException)
  IOException getCause()

class NotSerializableException extends ObjectStreamException
  new()
  new(String)

abstract class ObjectStreamException extends IOException
