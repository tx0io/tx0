mod common;

use common::example;

#[test]
fn sql_from_strings() {
    example(
        "sql-from-strings",
        r#"
using System.Data.SqlClient;

class Users
{
    const string TABLE = "users";

    void Find(SqlConnection connection, string name, int id)
    {
        var a = new SqlCommand("SELECT * FROM users WHERE name = '" + name + "'", connection); // want "SQL text is built from strings; values in it can change the statement"
        var b = new SqlCommand("SELECT * FROM " + TABLE, connection);
        a.CommandText = $"DELETE FROM users WHERE id = {id}"; // want "SQL text is built from strings; values in it can change the statement"
        b.CommandText = "SELECT 1";
    }
}
"#,
    );
}
