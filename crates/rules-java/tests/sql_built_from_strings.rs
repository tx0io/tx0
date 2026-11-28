mod common;

use common::example;

#[test]
fn sql_built_from_strings() {
    example(
        "sql-built-from-strings",
        r#"
import java.sql.Connection;
import java.sql.SQLException;
import java.sql.Statement;

class Users {
  void find(Connection c, Statement s, String name) throws SQLException {
    s.executeQuery("SELECT * FROM users WHERE name = '" + name + "'"); // want "the query is put together from strings at run time"
    String sql = "DELETE FROM users WHERE id = " + name;
    s.executeUpdate(sql); // want "the query is put together"
    c.prepareStatement("SELECT * FROM users WHERE name = ?");
    s.execute("SELECT 1");
  }
}
"#,
    );
}

#[test]
fn query_from_strings_sql_concatenation() {
    example(
        "sql-built-from-strings",
        r#"
import java.sql.Connection;
import java.sql.Statement;

class Users {
  private static final String TABLE = "users";

  void find(Connection connection, Statement statement, String name, int id) throws Exception {
    statement.executeQuery("SELECT * FROM users WHERE name = '" + name + "'"); // want "the query is put together from strings at run time"
    statement.executeQuery("SELECT * FROM " + TABLE);
    String sql = "DELETE FROM users WHERE id = " + id;
    statement.executeUpdate(sql); // want "the query is put together"
    connection.prepareStatement(String.format("select * from %s where id = ?", name)); // want "the query is put together"
    connection.prepareStatement("SELECT * FROM users WHERE id = ?");
    statement.execute("echo " + name);
  }
}
"#,
    );
}
