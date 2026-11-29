mod common;

use common::example;

#[test]
fn protocol_violation() {
    example(
        "protocol-violation",
        r#"
import java.sql.*;
import java.util.*;
import java.util.stream.*;
import javax.crypto.Cipher;
import org.apache.kafka.streams.kstream.KStream;

class Uses {
  byte[] early(byte[] data) throws Exception {
    Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
    return c.doFinal(data); // want "`doFinal` is called on a `Cipher` in state `New`"
  }

  byte[] fine(byte[] data, java.security.Key key) throws Exception {
    Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
    c.init(Cipher.ENCRYPT_MODE, key);
    return c.doFinal(data);
  }

  byte[] maybe(byte[] data, java.security.Key key, boolean ready) throws Exception {
    Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
    if (ready) {
      c.init(Cipher.ENCRYPT_MODE, key);
    }
    return c.doFinal(data);
  }

  int afterClose(Connection conn) throws SQLException {
    Statement st = conn.createStatement();
    ResultSet rs = st.executeQuery("select 1");
    rs.close();
    return rs.next() ? 1 : 0; // want "`next` is called on a `ResultSet` in state `Closed`"
  }

  long reused(List<String> names) {
    Stream<String> s = names.stream();
    long n = s.count();
    return n + s.filter(x -> x.isEmpty()).count(); // want "`filter` is called on a `Stream` in state `Used`"
  }

  void removeTwice(List<String> names) {
    Iterator<String> it = names.iterator();
    it.next();
    it.remove();
    it.remove(); // want "`remove` is called on a `Iterator` in state `Removed`"
  }

  void loop(List<String> names) {
    Iterator<String> it = names.iterator();
    while (it.hasNext()) {
      if (it.next().isEmpty()) {
        it.remove();
      }
    }
  }

  void closeIt(ResultSet rs) throws SQLException {
    rs.close();
  }

  boolean throughHelper(Statement st) throws SQLException {
    ResultSet rs = st.executeQuery("select 1");
    closeIt(rs);
    return rs.next(); // want "`next` is called on a `ResultSet` in state `Closed`"
  }

  void stored(Statement st) throws SQLException {
    ResultSet rs = st.executeQuery("select 1");
    keep(rs);
    rs.close();
    rs.next(); // want "`next` is called"
  }

  void topology(org.apache.kafka.streams.StreamsBuilder builder) {
    KStream<String, String> events = builder.stream("events");
    events.filter((k, v) -> v != null);
    events.filter((k, v) -> v.isEmpty());
  }

  void keep(Object o) {
  }
}
"#,
    );
}
