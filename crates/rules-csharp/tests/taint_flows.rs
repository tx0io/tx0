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

/// A project's own HTTP client, as in Radarr: its `HttpRequest` is not the request of
/// ASP.NET Core, and its `ExecuteAsync(request)` runs no SQL.
const OWN_HTTP_CLIENT: [(&str, &str); 3] = [
    (
        "src/NzbDrone.Common/Http/HttpRequest.cs",
        r"
using System.Collections.Generic;

namespace NzbDrone.Common.Http
{
    public class HttpRequest
    {
        public HttpRequest(string url)
        {
            Url = url;
            Headers = new Dictionary<string, string>();
        }

        public string Url { get; set; }
        public string Method { get; set; }
        public Dictionary<string, string> Headers { get; set; }
    }
}
",
    ),
    (
        "src/NzbDrone.Common/Http/HttpClient.cs",
        r#"
using System.Threading.Tasks;

namespace NzbDrone.Common.Http
{
    public interface IHttpClient
    {
        string Execute(HttpRequest request);
        Task<string> ExecuteAsync(HttpRequest request);
    }

    public class HttpClient : IHttpClient
    {
        private readonly System.Net.Http.HttpClient _client = new System.Net.Http.HttpClient();

        public virtual string Execute(HttpRequest request)
        {
            return ExecuteAsync(request).GetAwaiter().GetResult();
        }

        public virtual async Task<string> ExecuteAsync(HttpRequest request)
        {
            return await _client.GetStringAsync(request.Url);
        }

        public Task<string> GetAsync(HttpRequest request)
        {
            request.Method = "GET";
            return ExecuteAsync(request);
        }
    }
}
"#,
    ),
    (
        "src/NzbDrone.Core/Notifications/Trakt/TraktProxy.cs",
        r#"
using NzbDrone.Common.Http;

namespace NzbDrone.Core.Notifications.Trakt
{
    public class TraktProxy
    {
        private readonly IHttpClient _httpClient;
        private readonly HttpClient _client;

        public TraktProxy(IHttpClient httpClient, HttpClient client)
        {
            _httpClient = httpClient;
            _client = client;
        }

        public string AddToCollection(HttpRequest request)
        {
            request.Headers.Add("trakt-api-version", "2");
            return _httpClient.Execute(request);
        }

        public string Fetch(HttpRequest request)
        {
            return _client.ExecuteAsync(request).GetAwaiter().GetResult();
        }
    }
}
"#,
    ),
];

#[test]
fn own_http_request_is_no_sql_query_from_request() {
    project_example("sql-query-from-request", &OWN_HTTP_CLIENT);
}

#[test]
fn own_http_request_is_no_request_url_fetched() {
    project_example("request-url-fetched", &OWN_HTTP_CLIENT);
}

/// Request objects of ASP.NET Core in a controller, a helper the controller passes them to,
/// an extension method, middleware and a qualified parameter: all still input.
const ASP_NET_REQUESTS: [(&str, &str); 6] = [
    (
        "Controllers/ReportsController.cs",
        r#"
using Microsoft.AspNetCore.Mvc;
using Reports.Http;

public class ReportsController : ControllerBase
{
private readonly ReportQueries _queries;

public IActionResult Run()
{
    return Ok(_queries.ByName(Request)); // want "input reaches the text of an SQL query through `SqlCommand.new`"
}

public IActionResult Execute(string name)
{
    return Ok(_queries.Run("DELETE FROM Reports WHERE Name = '" + name + "'")); // want "input reaches the text of an SQL query through `Connection.Execute`"
}
}
"#,
    ),
    (
        "Data/ReportQueries.cs",
        r#"
using Microsoft.Data.SqlClient;

namespace Reports.Http;

public class ReportQueries
{
private readonly SqlConnection _connection;

public object ByName(HttpRequest request)
{
    var name = request.Query["name"].ToString();
    return new SqlCommand("SELECT * FROM Reports WHERE Name = '" + name + "'", _connection).ExecuteScalar();
}

public int Run(string sql)
{
    return Database.Connection.Execute(sql);
}
}
"#,
    ),
    (
        "Data/RequestExtensions.cs",
        r#"
using Microsoft.Data.SqlClient;

public static class RequestExtensions
{
public static object Filtered(this HttpRequest request)
{
    var filter = request.Query["filter"].ToString();
    return new SqlCommand("SELECT * FROM Reports WHERE " + filter, Database.Connection).ExecuteScalar(); // want "input reaches the text of an SQL query through `SqlCommand.new`"
}
}
"#,
    ),
    (
        "Web/AuditMiddleware.cs",
        r#"
using Microsoft.Data.SqlClient;

namespace Shop.Http;

public class AuditMiddleware
{
private readonly RequestDelegate _next;

public AuditMiddleware(RequestDelegate next)
{
    _next = next;
}

public object InvokeAsync(HttpContext context)
{
    var path = context.Request.Path.ToString();
    return new SqlCommand("INSERT INTO Audit VALUES ('" + path + "')", Database.Connection).ExecuteScalar(); // want "input reaches the text of an SQL query through `SqlCommand.new`"
}
}
"#,
    ),
    (
        "Web/RequestLog.cs",
        r#"
using Microsoft.AspNetCore.Http;
using Microsoft.Data.SqlClient;

public static class RequestLog
{
public static object Write(HttpRequest request)
{
    var agent = request.Headers["User-Agent"].ToString();
    return new SqlCommand("INSERT INTO Log VALUES ('" + agent + "')", Database.Connection).ExecuteScalar(); // want "input reaches the text of an SQL query through `SqlCommand.new`"
}
}
"#,
    ),
    (
        "Web/HostLog.cs",
        r#"
using Microsoft.Data.SqlClient;

public static class HostLog
{
public static object Write(Microsoft.AspNetCore.Http.HttpContext context)
{
    var host = context.Request.Host.ToString();
    return new SqlCommand("INSERT INTO Log VALUES ('" + host + "')", Database.Connection).ExecuteScalar(); // want "input reaches the text of an SQL query through `SqlCommand.new`"
}
}
"#,
    ),
];

#[test]
fn request_objects_of_asp_net_core_stay_input() {
    project_example("sql-query-from-request", &ASP_NET_REQUESTS);
}

#[test]
fn request_object_is_no_query_text() {
    project_example(
        "sql-query-from-request",
        &[(
            "Controllers/FeedController.cs",
            r"
using Microsoft.AspNetCore.Mvc;

public class FeedController : Controller
{
    public IActionResult Load([FromBody] FeedRequest request)
    {
        return Ok(Execute(request));
    }

    public IActionResult Query([FromBody] FeedRequest request)
    {
        return Ok(Feeds.ExecuteAsync(request));
    }

    private static string Execute(FeedRequest request)
    {
        return request.Url;
    }
}
",
        )],
    );
}
