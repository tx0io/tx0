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

#[test]
fn sql_from_strings_in_dapper() {
    example(
        "sql-from-strings",
        r#"
using System.Data;
using System.Threading.Tasks;
using Dapper;

class UserRepository
{
    const string TABLE = "users";

    object A(IDbConnection db, string name) => db.Query<int>("SELECT Id FROM Users WHERE Name = '" + name + "'"); // want "SQL text is built from strings"
    int B(IDbConnection db, string name) => db.Execute($"DELETE FROM Users WHERE Name = '{name}'"); // want "SQL text is built from strings"
    object C(IDbConnection db, string name) => SqlMapper.Query(db, $"SELECT * FROM Users WHERE Name = '{name}'"); // want "SQL text is built from strings"
    Task<int> D(IDbConnection db, string n) => db.ExecuteAsync("UPDATE T SET a = 1 WHERE n = '" + n + "'"); // want "SQL text is built from strings"
    object E(IDbConnection db, string name) => db.Query<int>("SELECT Id FROM Users WHERE Name = @name", new { name });
    object F(IDbConnection db) => db.Query<int>("SELECT COUNT(*) FROM " + TABLE);
    object H(IDbConnection db, string table) => db.Query<int>("SELECT COUNT(*) FROM " + table);
    int I(IDbConnection db, string ids) => db.Execute($"DELETE FROM Users WHERE Id IN ({ids})"); // want "SQL text is built from strings"
    void G(ICommandRunner runner, string name) => runner.Execute($"greet {name}");
}
"#,
    );
}

#[test]
fn sql_from_strings_through_a_local() {
    example(
        "sql-from-strings",
        r#"
using System.Linq;
using Microsoft.EntityFrameworkCore;

class Reports
{
    int Count(ShopContext db, string table)
    {
        var sql = $"SELECT COUNT(*) AS Value FROM {table}";
        return db.Database.SqlQueryRaw<int>(sql).Single(); // want "SQL text is built from strings"
    }

    int Delete(ShopContext db, string name)
    {
        string sql = "DELETE FROM Users WHERE Name = '" + name + "'";
        return db.Database.ExecuteSqlRaw(sql); // want "SQL text is built from strings"
    }

    int Fixed(ShopContext db)
    {
        var sql = "SELECT COUNT(*) AS Value FROM Users";
        return db.Database.SqlQueryRaw<int>(sql).Single();
    }

    int Changed(ShopContext db, string table)
    {
        var sql = $"SELECT COUNT(*) AS Value FROM {table}";
        sql = "SELECT 1 AS Value";
        return db.Database.SqlQueryRaw<int>(sql).Single();
    }
}
"#,
    );
}
