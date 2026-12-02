mod common;

use common::example;

#[test]
fn unclosed_stream_in_chain() {
    example(
        "unclosed-stream-in-chain",
        r#"
import java.io.BufferedReader;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.FileReader;
import java.io.FileWriter;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.PrintWriter;
import java.io.StringReader;
import java.net.URL;
import java.nio.channels.FileChannel;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Properties;
import java.util.Scanner;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import com.google.gson.Gson;

class Loader {
  private final Gson gson = new Gson();

  byte[] head(String path) throws IOException {
    return new FileInputStream(path).readNBytes(16); // want "this stream is opened and used in one expression, and nothing closes it"
  }

  String first(String path) throws IOException {
    return new BufferedReader(new FileReader(path)).readLine(); // want "this stream is opened and used in one expression, and nothing closes it"
  }

  void save(File file, String text) throws IOException {
    new FileWriter(file).write(text); // want "this stream is opened and used in one expression, and nothing closes it"
  }

  long count(Path log) throws IOException {
    return Files.lines(log).filter(l -> l.contains("ERROR")).count(); // want "this stream is opened and used in one expression, and nothing closes it"
  }

  List<Path> children(Path dir) throws IOException {
    return Files.list(dir).collect(Collectors.toList()); // want "this stream is opened and used in one expression, and nothing closes it"
  }

  byte[] fetch(String address) throws IOException {
    return new URL(address).openStream().readAllBytes(); // want "this stream is opened and used in one expression, and nothing closes it"
  }

  String line(String path) throws IOException {
    return new Scanner(new File(path)).nextLine(); // want "this stream is opened and used in one expression, and nothing closes it"
  }

  void report(String path) throws IOException {
    new PrintWriter(path).println("done"); // want "this stream is opened and used in one expression, and nothing closes it"
  }

  Properties settings(String path) throws IOException {
    Properties props = new Properties();
    props.load(new FileInputStream(path)); // want "this stream is opened and used in one expression, and nothing closes it"
    return props;
  }

  Object json(String path) throws IOException {
    return gson.fromJson(new FileReader(path), Object.class); // want "this stream is opened and used in one expression, and nothing closes it"
  }
}
"#,
    );
}

#[test]
fn unclosed_stream_in_chain_left_alone() {
    example(
        "unclosed-stream-in-chain",
        r"
import java.io.BufferedReader;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.FileReader;
import java.io.FileWriter;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.PrintWriter;
import java.io.StringReader;
import java.net.URL;
import java.nio.channels.FileChannel;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Properties;
import java.util.Scanner;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import com.google.gson.Gson;

class Kept {
  // Not reported: each of these closes the stream or hands it on.
  Stream<String> lines(Path log) throws IOException {
    return Files.lines(log).filter(l -> !l.isEmpty());
  }

  long closed(Path log) throws IOException {
    try (Stream<String> lines = Files.lines(log).filter(l -> !l.isEmpty())) {
      return lines.count();
    }
  }

  FileChannel channel(String path) throws IOException {
    return new FileInputStream(path).getChannel();
  }

  void dump(Path path) throws IOException {
    Files.copy(path, new FileOutputStream(java.io.FileDescriptor.out));
  }

  void touch(String path) throws IOException {
    new FileOutputStream(path).close();
  }

  String text(String value) {
    return new Scanner(value).next();
  }

  String wrapped(InputStream in) throws IOException {
    return new BufferedReader(new InputStreamReader(in)).readLine();
  }

  String fromString(String value) throws IOException {
    return new BufferedReader(new StringReader(value)).readLine();
  }

  void register(List<InputStream> open, String path) throws IOException {
    open.add(new FileInputStream(path));
  }

  Properties managed(String path) throws IOException {
    Properties props = new Properties();
    try (InputStream in = new FileInputStream(path)) {
      props.load(in);
    }
    return props;
  }

  int custom(String path) throws IOException {
    return new FileInputStream(path) {
      @Override
      public void close() {}
    }.read();
  }
}
",
    );
}

#[test]
fn unclosed_jdbc_resource() {
    example(
        "unclosed-jdbc-resource",
        r#"
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.List;
import javax.sql.DataSource;

class ItemDao {
  private Connection connection;
  private DataSource source;

  void rename(long id, String name) throws SQLException {
    PreparedStatement update = connection.prepareStatement("UPDATE item SET name = ? WHERE id = ?"); // want "the statement `update` is opened but never closed"
    update.setString(1, name);
    update.setLong(2, id);
    update.executeUpdate();
  }

  int count(Connection db) throws SQLException {
    Statement statement = db.createStatement(); // want "the statement `statement` is opened but never closed"
    ResultSet rows = statement.executeQuery("SELECT COUNT(*) FROM item");
    rows.next();
    return rows.getInt(1);
  }

  void drop() throws SQLException {
    connection.createStatement().execute("DROP TABLE item"); // want "this statement is opened and used in one expression, and nothing closes it"
  }

  boolean ping(String url) throws SQLException {
    Connection db = DriverManager.getConnection(url); // want "the connection `db` is opened but never closed"
    return db.isValid(1);
  }

  boolean live() throws SQLException {
    Connection db = source.getConnection(); // want "the connection `db` is opened but never closed"
    return db.isValid(1);
  }

  // Not reported: closed, managed, handed on, or made on a connection the method owns.
  void closed(long id) throws SQLException {
    PreparedStatement delete = connection.prepareStatement("DELETE FROM item WHERE id = ?");
    delete.setLong(1, id);
    delete.executeUpdate();
    delete.close();
  }

  void managed(long id) throws SQLException {
    try (PreparedStatement delete = connection.prepareStatement("DELETE FROM item WHERE id = ?")) {
      delete.setLong(1, id);
      delete.executeUpdate();
    }
  }

  PreparedStatement prepared() throws SQLException {
    PreparedStatement select = connection.prepareStatement("SELECT * FROM item");
    return select;
  }

  void kept(List<Statement> open) throws SQLException {
    Statement statement = connection.createStatement();
    open.add(statement);
  }

  int owned(String url) throws SQLException {
    try (Connection db = DriverManager.getConnection(url)) {
      Statement statement = db.createStatement();
      ResultSet rows = statement.executeQuery("SELECT COUNT(*) FROM item");
      rows.next();
      return rows.getInt(1);
    }
  }

  void local(String url) throws SQLException {
    Connection db = DriverManager.getConnection(url);
    Statement statement = db.createStatement();
    statement.execute("DELETE FROM item");
    db.close();
  }

  Connection open(String url) throws SQLException {
    Connection db = DriverManager.getConnection(url);
    db.setAutoCommit(false);
    return db;
  }
}
"#,
    );
}

#[test]
fn zip_entry_path_traversal() {
    example(
        "zip-entry-path-traversal",
        r#"
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

class Unzip {
  void extract(ZipInputStream zip, File target) throws IOException {
    ZipEntry entry;
    while ((entry = zip.getNextEntry()) != null) {
      File out = new File(target, entry.getName()); // want "the entry name can contain `../`"
      Files.copy(zip, out.toPath());
    }
  }

  void extractTo(ZipInputStream zip, Path target) throws IOException {
    for (ZipEntry e = zip.getNextEntry(); e != null; e = zip.getNextEntry()) {
      String name = e.getName();
      Files.copy(zip, target.resolve(name)); // want "the entry name can contain `../`"
      new FileOutputStream(target + File.separator + name).close(); // want "the entry name can contain `../`"
    }
  }

  void checked(ZipInputStream zip, Path target) throws IOException {
    ZipEntry entry = zip.getNextEntry();
    Path out = target.resolve(entry.getName()).normalize();
    if (!out.startsWith(target)) {
      throw new IOException("bad entry " + entry.getName());
    }
    Files.copy(zip, out);
  }

  void listed(ZipInputStream zip) throws IOException {
    ZipEntry entry = zip.getNextEntry();
    System.out.println(Paths.get("listing").getFileName() + entry.getName());
  }

  void helper(ZipInputStream zip, Path target) throws IOException {
    ZipEntry entry = zip.getNextEntry();
    Path out = target.resolve(entry.getName());
    checkDirectoryTraversal(target, out);
    Files.copy(zip, out);
  }

  boolean named(ZipEntry entry, Path wanted) {
    return Path.of(entry.getName()).equals(wanted);
  }

  void checkDirectoryTraversal(Path root, Path path) {}

  File config(File dir, InputStream in) {
    return new File(dir, getClass().getName());
  }
}
"#,
    );
}
