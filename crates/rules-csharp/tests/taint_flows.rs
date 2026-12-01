mod common;

use common::project_example;

#[test]
fn sql_query_from_request() {
    project_example(
        "sql-query-from-request",
        &[
            (
                "Controllers/UsersController.cs",
                r#"
using Microsoft.AspNetCore.Mvc;

public class UsersController : ControllerBase
{
    private readonly IUserRepository _users;

    public UsersController(IUserRepository users)
    {
        _users = users;
    }

    public IActionResult Find(string name)
    {
        return Ok(_users.FindByName(name)); // want "input reaches the text of an SQL query through `SqlCommand.new`"
    }

    public IActionResult Page(int page)
    {
        return Ok(_users.FindPage(page));
    }

    public IActionResult Search()
    {
        var term = Request.Query["q"].ToString();
        return Ok(_users.FindSafe(term));
    }
}
"#,
            ),
            (
                "Data/UserRepository.cs",
                r#"
using Microsoft.Data.SqlClient;

public interface IUserRepository
{
    object FindByName(string name);
    object FindPage(int page);
    object FindSafe(string term);
}

public class UserRepository : IUserRepository
{
    private readonly SqlConnection _connection;

    public object FindByName(string name)
    {
        var command = new SqlCommand("SELECT * FROM Users WHERE Name = '" + name + "'", _connection);
        return command.ExecuteScalar();
    }

    public object FindPage(int page)
    {
        var command = new SqlCommand("SELECT * FROM Users OFFSET " + page, _connection);
        return command.ExecuteScalar();
    }

    public object FindSafe(string term)
    {
        var command = new SqlCommand("SELECT * FROM Users WHERE Name = @name", _connection);
        command.Parameters.AddWithValue("@name", term);
        return command.ExecuteScalar();
    }
}
"#,
            ),
        ],
    );
}

#[test]
fn sql_query_from_request_through_entity_framework() {
    project_example(
        "sql-query-from-request",
        &[(
            "Controllers/OrdersController.cs",
            r#"
using Microsoft.AspNetCore.Mvc;
using Microsoft.EntityFrameworkCore;

public class OrdersController : Controller
{
    private readonly ShopContext _db;

    public IActionResult ByCustomer(string customer)
    {
        var raw = _db.Orders.FromSqlRaw($"SELECT * FROM Orders WHERE Customer = '{customer}'"); // want "input reaches the text of an SQL query through `FromSqlRaw`"
        var safe = _db.Orders.FromSqlInterpolated($"SELECT * FROM Orders WHERE Customer = {customer}");
        return View(raw.Concat(safe));
    }
}
"#,
        )],
    );
}

#[test]
fn request_value_in_command() {
    project_example(
        "request-value-in-command",
        &[
            (
                "Controllers/PingController.cs",
                r#"
using Microsoft.AspNetCore.Mvc;

public class PingController : Controller
{
    public IActionResult Ping()
    {
        var host = Request.Query["host"].ToString();
        return Content(Shell.Run("ping -c 1 " + host)); // want "input reaches a command through `Process.Start`"
    }

    public IActionResult Uptime()
    {
        return Content(Shell.Run("uptime"));
    }
}
"#,
            ),
            (
                "Support/Shell.cs",
                r#"
using System.Diagnostics;

public static class Shell
{
    public static string Run(string command)
    {
        var process = Process.Start("/bin/sh", "-c " + command);
        return process.StandardOutput.ReadToEnd();
    }
}
"#,
            ),
        ],
    );
}

#[test]
fn request_path_in_file_access() {
    project_example(
        "request-path-in-file-access",
        &[
            (
                "Controllers/FilesController.cs",
                r#"
using Microsoft.AspNetCore.Mvc;

public class FilesController : Controller
{
    private readonly Storage _storage = new Storage();

    public IActionResult Show(string name)
    {
        return Content(_storage.Read(name)); // want "input reaches a file path through `File.ReadAllText`"
    }

    public IActionResult ShowSafe(string name)
    {
        return Content(_storage.Read(Path.GetFileName(name)));
    }
}
"#,
            ),
            (
                "Services/Storage.cs",
                r#"
using System.IO;

public class Storage
{
    private const string Root = "/srv/files";

    public string Read(string name)
    {
        return File.ReadAllText(Path.Combine(Root, name));
    }
}
"#,
            ),
        ],
    );
}

#[test]
fn request_url_fetched() {
    project_example(
        "request-url-fetched",
        &[(
            "Controllers/ProxyController.cs",
            r#"
using System.Net.Http;
using Microsoft.AspNetCore.Mvc;

public class ProxyController : Controller
{
    private readonly HttpClient _http;

    public async Task<IActionResult> Fetch(string url)
    {
        var body = await _http.GetStringAsync(url); // want "input reaches the address of an outgoing connection through `HttpClient.GetStringAsync`"
        return Content(body);
    }

    public async Task<IActionResult> Weather(string city)
    {
        var body = await _http.GetStringAsync("https://api.example.com/weather?city=" + city);
        return Content(body);
    }
}
"#,
        )],
    );
}

#[test]
fn request_value_in_page() {
    project_example(
        "request-value-in-page",
        &[(
            "Controllers/SearchController.cs",
            r#"
using System.Net;
using Microsoft.AspNetCore.Mvc;

public class SearchController : Controller
{
    public IActionResult Results(string q)
    {
        return Content("<h1>" + q + "</h1>", "text/html"); // want "input reaches an HTML response through `Controller.Content`"
    }

    public IActionResult Encoded(string q)
    {
        return Content("<h1>" + WebUtility.HtmlEncode(q) + "</h1>", "text/html");
    }

    public IActionResult Plain(string q)
    {
        return Content(q);
    }
}
"#,
        )],
    );
}

#[test]
fn ldap_filter_from_request() {
    project_example(
        "ldap-filter-from-request",
        &[(
            "Controllers/DirectoryController.cs",
            r#"
using System.DirectoryServices;
using Microsoft.AspNetCore.Mvc;

public class DirectoryController : Controller
{
    public IActionResult Find(string user)
    {
        var searcher = new DirectorySearcher();
        searcher.Filter = "(uid=" + user + ")"; // want "input reaches an LDAP filter through `DirectorySearcher.set_Filter`"
        return Ok(searcher.FindOne());
    }
}
"#,
        )],
    );
}

#[test]
fn xpath_from_request() {
    project_example(
        "xpath-from-request",
        &[(
            "Controllers/CatalogController.cs",
            r#"
using System.Xml;
using Microsoft.AspNetCore.Mvc;

public class CatalogController : Controller
{
    private readonly XmlDocument _doc = new XmlDocument();

    public IActionResult Item(string name)
    {
        var node = _doc.SelectSingleNode("//item[@name='" + name + "']"); // want "input reaches an XPath expression through `XmlDocument.SelectSingleNode`"
        return Content(node.InnerText);
    }
}
"#,
        )],
    );
}

#[test]
fn sql_query_from_request_in_minimal_api() {
    project_example(
        "sql-query-from-request",
        &[(
            "Program.cs",
            r#"
using Microsoft.EntityFrameworkCore;

public static class Routes
{
    public static void Map(WebApplication app)
    {
        app.MapGet("/orders", (string customer, ShopContext db) =>
            db.Orders.FromSqlRaw($"SELECT * FROM Orders WHERE Customer = '{customer}'")); // want "input reaches the text of an SQL query through `FromSqlRaw`"
        app.MapGet("/orders/{id}", (int id, ShopContext db) =>
            db.Orders.FromSqlRaw($"SELECT * FROM Orders WHERE Id = {id}"));
        var names = new[] { "a" }.Select((string name) => $"SELECT * FROM Orders WHERE Customer = '{name}'");
    }
}
"#,
        )],
    );
}
