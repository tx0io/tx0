mod common;

use common::project_example;

#[test]
fn sql_query_from_request() {
    project_example(
        "sql-query-from-request",
        &[
            (
                "src/main/java/app/web/UserServlet.java",
                r#"
package app.web;

import java.io.IOException;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.SQLException;
import java.sql.Statement;
import javax.servlet.http.HttpServlet;
import javax.servlet.http.HttpServletRequest;
import javax.servlet.http.HttpServletResponse;

public class UserServlet extends HttpServlet {
  private Connection connection;

  @Override
  protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
    String name = request.getParameter("name");
    try {
      Statement statement = connection.createStatement();
      statement.executeQuery("SELECT * FROM users WHERE name = '" + name + "'"); // want "input reaches the text of an SQL query through `Statement.executeQuery`"
      PreparedStatement prepared = connection.prepareStatement("SELECT * FROM users WHERE name = ?");
      prepared.setString(1, name);
      prepared.executeQuery();
      int id = Integer.parseInt(request.getParameter("id"));
      statement.executeQuery("SELECT * FROM users WHERE id = " + id);
    } catch (SQLException e) {
      response.sendError(500);
    }
  }
}
"#,
            ),
            (
                "src/main/java/app/web/UserController.java",
                r#"
package app.web;

import app.data.UserDao;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

@RestController
public class UserController {
  private final UserDao users;

  public UserController(UserDao users) {
    this.users = users;
  }

  @GetMapping("/users")
  public Object find(@RequestParam String name, @RequestParam long page) {
    users.byPage(page);
    return users.byName(name); // want "input reaches the text of an SQL query through `JdbcTemplate.queryForList`"
  }
}
"#,
            ),
            (
                "src/main/java/app/data/UserDao.java",
                r"
package app.data;

import java.util.List;
import java.util.Map;

public interface UserDao {
  List<Map<String, Object>> byName(String name);

  List<Map<String, Object>> byPage(long page);
}
",
            ),
            (
                "src/main/java/app/data/JdbcUserDao.java",
                r#"
package app.data;

import java.util.List;
import java.util.Map;
import org.springframework.jdbc.core.JdbcTemplate;

public class JdbcUserDao implements UserDao {
  private final JdbcTemplate jdbc;

  public JdbcUserDao(JdbcTemplate jdbc) {
    this.jdbc = jdbc;
  }

  @Override
  public List<Map<String, Object>> byName(String name) {
    return jdbc.queryForList(query(name));
  }

  @Override
  public List<Map<String, Object>> byPage(long page) {
    return jdbc.queryForList("SELECT * FROM users LIMIT 20 OFFSET " + page * 20);
  }

  private String query(String name) {
    return "SELECT * FROM users WHERE name = '" + name + "'";
  }
}
"#,
            ),
        ],
    );
}

/// Spring binds a `String` parameter of a controller method without annotations to the
/// request parameter of its name, as `@RequestParam` does.
/// Values bound to `?` go apart from the text. As in nacos, the call
/// `db.queryOne(sql, new Object[] {name}, MAPPER)` names an interface whose subtype also
/// declares an overload `queryOne(JdbcTemplate, String, RowMapper)` with three parameters;
/// that one takes a `JdbcTemplate` first and is not the method called, so the bound value
/// does not become the text of its query.
#[test]
fn bound_arguments_reach_no_overload_with_other_parameter_types() {
    project_example(
        "sql-query-from-request",
        &[
            (
                "src/main/java/app/web/ItemController.java",
                r#"
package app.web;

import app.data.DatabaseOperate;
import org.springframework.jdbc.core.RowMapper;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

@RestController
public class ItemController {
  private static final RowMapper<String> MAPPER = (rs, i) -> rs.getString(1);
  private DatabaseOperate db;

  @GetMapping("/item")
  public String item(@RequestParam String name) {
    String sql = "SELECT v FROM items WHERE name = ?";
    db.queryOne(sql, new Object[] {name}, MAPPER);
    return db.queryOne("SELECT v FROM items WHERE name = '" + name + "'", new Object[0], MAPPER); // want "input reaches the text of an SQL query through `JdbcTemplate.queryForObject`"
  }
}
"#,
            ),
            (
                "src/main/java/app/data/DatabaseOperate.java",
                r"
package app.data;

import org.springframework.jdbc.core.RowMapper;

public interface DatabaseOperate {
  <R> R queryOne(String sql, Class<R> cls);

  <R> R queryOne(String sql, Object[] args, RowMapper<R> mapper);
}
",
            ),
            (
                "src/main/java/app/data/BaseDatabaseOperate.java",
                r"
package app.data;

import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.jdbc.core.RowMapper;

public interface BaseDatabaseOperate extends DatabaseOperate {
  default <R> R queryOne(JdbcTemplate jdbcTemplate, String sql, RowMapper<R> mapper) {
    return jdbcTemplate.queryForObject(sql, mapper);
  }

  default <R> R queryOne(JdbcTemplate jdbcTemplate, String sql, Object[] args, RowMapper<R> mapper) {
    return jdbcTemplate.queryForObject(sql, args, mapper);
  }
}
",
            ),
            (
                "src/main/java/app/data/StandaloneDatabaseOperate.java",
                r"
package app.data;

import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.jdbc.core.RowMapper;

public class StandaloneDatabaseOperate implements BaseDatabaseOperate {
  private JdbcTemplate jdbcTemplate;

  @Override
  public <R> R queryOne(String sql, Class<R> cls) {
    return jdbcTemplate.queryForObject(sql, cls);
  }

  @Override
  public <R> R queryOne(String sql, Object[] args, RowMapper<R> mapper) {
    return queryOne(jdbcTemplate, sql, args, mapper);
  }
}
",
            ),
        ],
    );
}

#[test]
fn unannotated_spring_handler_parameters() {
    project_example(
        "sql-query-from-request",
        &[
            (
                "src/main/java/app/web/NoticeController.java",
                r#"
package app.web;

import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.stereotype.Controller;
import org.springframework.ui.Model;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.SessionAttribute;

@Controller
public class NoticeController {
  private JdbcTemplate jdbc;

  @PostMapping("/count")
  public Integer count(String status, Model model) {
    return jdbc.queryForObject("SELECT COUNT(*) FROM notice WHERE status = " + status, Integer.class); // want "input reaches the text of an SQL query through `JdbcTemplate.queryForObject`"
  }

  @PostMapping("/mine")
  public Integer mine(@SessionAttribute String user, Long id) {
    jdbc.queryForObject("SELECT COUNT(*) FROM notice WHERE id = " + id, Integer.class);
    return jdbc.queryForObject("SELECT COUNT(*) FROM notice WHERE owner = '" + user + "'", Integer.class);
  }

  public Integer helper(String status) {
    return jdbc.queryForObject("SELECT COUNT(*) FROM notice WHERE status = " + status, Integer.class);
  }
}
"#,
            ),
            (
                "src/main/java/app/data/NoticeDao.java",
                r#"
package app.data;

import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.web.bind.annotation.PostMapping;

public class NoticeDao {
  private JdbcTemplate jdbc;

  @PostMapping("/count")
  public Integer count(String status) {
    return jdbc.queryForObject("SELECT COUNT(*) FROM notice WHERE status = " + status, Integer.class);
  }
}
"#,
            ),
        ],
    );
}

/// A JAX-RS resource method receives the body of the request in its parameter without
/// annotations.
#[test]
fn unannotated_jaxrs_resource_parameters() {
    project_example(
        "request-value-deserialized",
        &[(
            "src/main/java/app/rest/ImportResource.java",
            r#"
package app.rest;

import java.io.ByteArrayInputStream;
import java.io.InputStream;
import java.io.ObjectInputStream;
import javax.ws.rs.POST;
import javax.ws.rs.Path;
import javax.ws.rs.core.Context;
import javax.ws.rs.core.UriInfo;

@Path("/import")
public class ImportResource {
  @POST
  public Object load(byte[] body) throws Exception {
    return new ObjectInputStream(new ByteArrayInputStream(body)).readObject(); // want "through `ObjectInputStream.new`"
  }

  @POST
  @Path("/stream")
  public Object stream(InputStream in) throws Exception {
    return new ObjectInputStream(in).readObject(); // want "through `ObjectInputStream.new`"
  }

  @POST
  @Path("/context")
  public Object context(@Context InputStream in, UriInfo info) throws Exception {
    return new ObjectInputStream(in).readObject();
  }

  public Object local(InputStream in) throws Exception {
    return new ObjectInputStream(in).readObject();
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
        &[(
            "src/main/java/app/Ping.java",
            r#"
package app;

import java.io.IOException;
import org.springframework.web.bind.annotation.PathVariable;

public class Ping {
  public void ping(@PathVariable String host) throws IOException {
    Runtime.getRuntime().exec("ping -c 1 " + host); // want "input reaches a command through `Runtime.exec`"
    new ProcessBuilder("ping", "-c", "1", host).start(); // want "input reaches a command through `ProcessBuilder.new`"
    Runtime.getRuntime().exec("uptime");
  }
}
"#,
        )],
    );
}

/// A value read from a map the class holds, and a value that matched a pattern it holds,
/// are no longer input; a map or pattern built in the handler is no check.
#[test]
fn values_checked_against_what_the_class_holds() {
    project_example(
        "request-value-in-command",
        &[(
            "src/main/java/app/Tools.java",
            r#"
package app;

import java.io.IOException;
import java.util.Map;
import java.util.regex.Pattern;
import org.springframework.web.bind.annotation.RequestParam;

public class Tools {
  private static final Map<String, String> TOOLS = Map.of("png", "optipng", "jpg", "jpegoptim");
  private static final Pattern HOSTNAME = Pattern.compile("[a-z0-9.-]{1,253}");

  public void optimize(@RequestParam String kind) throws IOException {
    String tool = TOOLS.getOrDefault(kind, "optipng");
    Runtime.getRuntime().exec(tool + " in.png");
  }

  public void ping(@RequestParam String host) throws IOException {
    if (!HOSTNAME.matcher(host).matches()) {
      throw new IllegalArgumentException("host");
    }
    Runtime.getRuntime().exec("ping -c 1 " + host);
  }

  public void literal(@RequestParam String host) throws IOException {
    if (!Pattern.matches("[a-z0-9.-]{1,253}", host)) {
      throw new IllegalArgumentException("host");
    }
    Runtime.getRuntime().exec("ping -c 1 " + host);
  }

  public void local(@RequestParam String kind) throws IOException {
    Map<String, String> tools = Map.of("png", kind);
    Runtime.getRuntime().exec(tools.getOrDefault(kind, "x") + " in.png"); // want "input reaches a command through `Runtime.exec`"
  }
}
"#,
        )],
    );
}

#[test]
fn request_path_in_file_access() {
    project_example(
        "request-path-in-file-access",
        &[(
            "src/main/java/app/Files.java",
            r#"
package app;

import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.nio.file.Path;
import java.nio.file.Paths;
import javax.servlet.http.HttpServletRequest;
import org.apache.commons.io.FilenameUtils;

public class Files {
  private static final Path BASE = Paths.get("/srv/files");

  public void read(HttpServletRequest request) throws IOException {
    String name = request.getParameter("file");
    new FileInputStream(new File("/srv/files", name)).close(); // want "input reaches a file path through `FileInputStream.new`"
    new File("/srv/files", FilenameUtils.getName(name)).delete();
    Path path = BASE.resolve(request.getParameter("other")).normalize();
    if (!path.startsWith(BASE)) {
      throw new IOException("outside");
    }
    path.toFile().delete();
  }
}
"#,
        )],
    );
}

/// A check in a function of the project that the canonical path of a file stays under
/// a directory, as `pathCheck` of Tomcat's manager, holds for a file the caller built from
/// its parameter; a check of something else does not.
#[test]
fn request_path_checked_by_a_function_of_the_project() {
    project_example(
        "request-path-in-file-access",
        &[(
            "src/main/java/app/Manager.java",
            r#"
package app;

import java.io.File;
import java.io.IOException;
import java.io.PrintWriter;
import javax.servlet.http.HttpServletRequest;

public class Manager {
  private File versioned = new File("/srv/versions");

  public void doGet(HttpServletRequest request, PrintWriter writer) {
    deploy(writer, request.getParameter("tag"));
    other(writer, request.getParameter("tag"));
  }

  protected void deploy(PrintWriter writer, String tag) {
    File uploadPath = new File(versioned, tag);
    if (!pathCheck(uploadPath, versioned, writer)) {
      return;
    }
    uploadPath.mkdirs();
  }

  protected void other(PrintWriter writer, String tag) {
    File uploadPath = new File(versioned, tag);
    if (!exists(uploadPath, writer)) {
      return;
    }
    uploadPath.mkdirs(); // want "input reaches a file path through `File.mkdirs`"
  }

  private static boolean pathCheck(File input, File expected, PrintWriter writer) {
    try {
      if (!input.getCanonicalFile().toPath().startsWith(expected.getCanonicalFile().toPath())) {
        writer.println("outside");
        return false;
      }
    } catch (IOException ioe) {
      writer.println("error");
      return false;
    }
    return true;
  }

  private static boolean exists(File input, PrintWriter writer) {
    if (!input.exists()) {
      writer.println("missing");
      return false;
    }
    return true;
  }
}
"#,
        )],
    );
}

#[test]
fn request_url_fetched() {
    project_example(
        "request-url-fetched",
        &[(
            "src/main/java/app/Fetch.java",
            r#"
package app;

import java.io.IOException;
import java.net.URL;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.client.RestTemplate;

public class Fetch {
  private final RestTemplate rest = new RestTemplate();

  public String fetch(@RequestParam String url, @RequestParam String id) throws IOException {
    new URL(url).openConnection().connect(); // want "input reaches the address of an outgoing connection through `URL.openConnection`"
    rest.getForObject(url, String.class); // want "input reaches the address of an outgoing connection through `RestTemplate.getForObject`"
    return rest.getForObject("https://api.example.com/items/" + id, String.class);
  }
}
"#,
        )],
    );
}

#[test]
fn open_redirect() {
    project_example(
        "open-redirect",
        &[(
            "src/main/java/app/Login.java",
            r#"
package app;

import java.io.IOException;
import javax.servlet.http.HttpServletRequest;
import javax.servlet.http.HttpServletResponse;
import org.springframework.web.bind.annotation.RequestParam;

public class Login {
  public void done(HttpServletRequest request, HttpServletResponse response) throws IOException {
    response.sendRedirect(request.getParameter("next")); // want "input reaches a redirect target through `HttpServletResponse.sendRedirect`"
    response.sendRedirect(request.getContextPath() + "/home");
  }

  public String back(@RequestParam String to) {
    if (to.startsWith("/")) {
      return "redirect:" + to;
    }
    return "redirect:/";
  }

  public String forward(@RequestParam String to) {
    return "redirect:" + target(to); // want "input reaches a redirect target through `redirect:`"
  }

  public String search(@RequestParam String q) {
    return "redirect:/search?q=" + q;
  }

  private String target(String to) {
    return to.trim();
  }
}
"#,
        )],
    );
}

#[test]
fn open_redirect_of_jaxrs_responses() {
    project_example(
        "open-redirect",
        &[(
            "src/main/java/app/rest/Links.java",
            r#"
package app.rest;

import java.net.URI;
import javax.ws.rs.GET;
import javax.ws.rs.Path;
import javax.ws.rs.QueryParam;
import javax.ws.rs.core.Response;

@Path("/links")
public class Links {
  @GET
  public Response go(@QueryParam("q") String q) {
    return Response.seeOther(URI.create(q)).build(); // want "input reaches a redirect target through `Response.seeOther`"
  }

  @GET
  @Path("/tmp")
  public Response tmp(@QueryParam("q") String q) {
    return Response.temporaryRedirect(URI.create(q)).build(); // want "input reaches a redirect target through `Response.temporaryRedirect`"
  }

  @GET
  @Path("/home")
  public Response home(@QueryParam("q") String q) {
    return Response.seeOther(URI.create("/home")).build();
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
            "src/main/java/app/Hello.java",
            r#"
package app;

import java.io.IOException;
import javax.servlet.http.HttpServlet;
import javax.servlet.http.HttpServletRequest;
import javax.servlet.http.HttpServletResponse;
import org.springframework.web.util.HtmlUtils;

public class Hello extends HttpServlet {
  @Override
  protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
    String name = request.getParameter("name");
    response.getWriter().println("<p>Hello, " + name + "</p>"); // want "input reaches an HTML response through `ServletWriter.println`"
    response.getWriter().println("<p>Hello, " + HtmlUtils.htmlEscape(name) + "</p>");
    response.getWriter().println("<p>" + name.length() + "</p>");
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
            "src/main/java/app/Directory.java",
            r#"
package app;

import javax.naming.NamingException;
import javax.naming.directory.DirContext;
import javax.naming.directory.SearchControls;
import org.springframework.ldap.support.LdapEncoder;
import org.springframework.web.bind.annotation.RequestParam;

public class Directory {
  private DirContext context;

  public Object find(@RequestParam String user) throws NamingException {
    context.search("ou=people", "(uid=" + LdapEncoder.filterEncode(user) + ")", new SearchControls());
    return context.search("ou=people", "(uid=" + user + ")", new SearchControls()); // want "input reaches an LDAP filter through `DirContext.search`"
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
            "src/main/java/app/Lookup.java",
            r#"
package app;

import javax.xml.xpath.XPath;
import javax.xml.xpath.XPathExpressionException;
import javax.xml.xpath.XPathFactory;
import org.springframework.web.bind.annotation.RequestParam;
import org.w3c.dom.Document;

public class Lookup {
  private Document users;

  public String find(@RequestParam String name) throws XPathExpressionException {
    XPath xpath = XPathFactory.newInstance().newXPath();
    xpath.evaluate("count(//user)", users);
    return xpath.evaluate("//user[@name='" + name + "']/email", users); // want "input reaches an XPath expression through `XPath.evaluate`"
  }
}
"#,
        )],
    );
}

#[test]
fn request_value_deserialized() {
    project_example(
        "request-value-deserialized",
        &[(
            "src/main/java/app/Upload.java",
            r#"
package app;

import java.io.IOException;
import java.io.ObjectInputStream;
import javax.servlet.http.HttpServletRequest;

public class Upload {
  public Object read(HttpServletRequest request) throws IOException, ClassNotFoundException {
    try (ObjectInputStream in = new ObjectInputStream(request.getInputStream())) { // want "input reaches a deserializer through `ObjectInputStream.new`"
      return in.readObject();
    }
  }
}
"#,
        )],
    );
}

#[test]
fn request_value_in_header() {
    project_example(
        "request-value-in-header",
        &[(
            "src/main/java/app/Headers.java",
            r#"
package app;

import javax.servlet.http.HttpServletRequest;
import javax.servlet.http.HttpServletResponse;

public class Headers {
  public void echo(HttpServletRequest request, HttpServletResponse response) {
    String lang = request.getParameter("lang");
    response.setHeader("Content-Language", lang); // want "input reaches a response header through `HttpServletResponse.setHeader`"
    response.setHeader("Content-Language", lang.replaceAll("[\r\n]", ""));
  }
}
"#,
        )],
    );
}

#[test]
fn request_value_logged() {
    project_example(
        "request-value-logged",
        &[(
            "src/main/java/app/Audit.java",
            r#"
package app;

import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.web.bind.annotation.RequestParam;

public class Audit {
  private static final Logger LOG = LoggerFactory.getLogger(Audit.class);

  public void login(@RequestParam String user) {
    LOG.info("login failed for {}", user); // want "input reaches a log line through `Logger.info`"
    LOG.info("login failed for {}", user.replace("\n", "_").replace("\r", "_"));
    LOG.info("login failed, name has {} characters", user.length());
  }
}
"#,
        )],
    );
}

#[test]
fn request_value_evaluated() {
    project_example(
        "request-value-evaluated",
        &[(
            "src/main/java/app/Calculator.java",
            r#"
package app;

import javax.script.ScriptEngine;
import javax.script.ScriptEngineManager;
import javax.script.ScriptException;
import org.springframework.expression.Expression;
import org.springframework.expression.ExpressionParser;
import org.springframework.expression.spel.standard.SpelExpressionParser;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

@RestController
public class Calculator {
  private final ExpressionParser parser = new SpelExpressionParser();

  @GetMapping("/calc")
  public Object calc(@RequestParam String formula) {
    Expression expression = parser.parseExpression(formula); // want "input reaches code that is run through `ExpressionParser.parseExpression`"
    return expression.getValue();
  }

  @GetMapping("/script")
  public Object script(@RequestParam String code) throws ScriptException {
    ScriptEngine engine = new ScriptEngineManager().getEngineByName("js");
    return engine.eval("var x = " + code); // want "input reaches code that is run through `ScriptEngine.eval`"
  }

  @GetMapping("/field")
  public Object field(@RequestParam int index) {
    return parser.parseExpression("items[" + index + "]").getValue();
  }

  @GetMapping("/fixed")
  public Object fixed(@RequestParam String name) {
    Object value = parser.parseExpression("T(java.lang.Math).PI").getValue();
    return name + value;
  }
}
"#,
        )],
    );
}

#[test]
fn upload_file_name_from_commons_fileupload() {
    project_example(
        "request-path-in-file-access",
        &[(
            "src/main/java/app/UploadServlet.java",
            r#"
package app;

import java.io.File;
import java.io.IOException;
import java.util.List;
import javax.servlet.http.HttpServlet;
import javax.servlet.http.HttpServletRequest;
import javax.servlet.http.HttpServletResponse;
import org.apache.commons.fileupload.FileItem;
import org.apache.commons.fileupload.disk.DiskFileItemFactory;
import org.apache.commons.fileupload.servlet.ServletFileUpload;

public class UploadServlet extends HttpServlet {
  private static final String UPLOAD_DIR = "/var/uploads";

  @Override
  protected void doPost(HttpServletRequest request, HttpServletResponse response) throws IOException {
    ServletFileUpload upload = new ServletFileUpload(new DiskFileItemFactory());
    try {
      List<FileItem> items = upload.parseRequest(request);
      for (FileItem item : items) {
        File target = new File(UPLOAD_DIR, item.getName());
        item.write(target); // want "input reaches a file path through `FileItem.write`"
        item.write(new File(UPLOAD_DIR, "upload-" + item.getSize()));
      }
    } catch (Exception e) {
      response.sendError(400);
    }
  }
}
"#,
        )],
    );
}

/// A method that answers a check, as a check of the host of a URL, is a check where its
/// answer is tested; one that throws when its check fails is one after any call.
#[test]
fn checks_in_methods_of_the_project() {
    project_example(
        "open-redirect",
        &[
            (
                "src/main/java/app/Third.java",
                r#"
package app;

import java.net.URI;
import java.net.URISyntaxException;
import java.util.Set;
import javax.servlet.http.HttpServletRequest;
import org.springframework.web.bind.annotation.RequestParam;
import app.util.Paths;

public class Third {
  private static final Set<String> HOSTS = Set.of("app.example.com");

  public String login(@RequestParam String state, HttpServletRequest request) {
    if (!isOwnPage(state, request)) {
      return "redirect:/";
    }
    return "redirect:" + state;
  }

  public String upload(@RequestParam String path) {
    Paths.check(path);
    return "redirect:/files/" + path + "/../" + path;
  }

  public String direct(@RequestParam String path) {
    Paths.check(path);
    return "redirect:" + path;
  }

  public String unchecked(@RequestParam String state, HttpServletRequest request) {
    isOwnPage(state, request);
    return "redirect:" + state; // want "input reaches a redirect target through `redirect:`"
  }

  private boolean isOwnPage(String state, HttpServletRequest request) {
    if (state.startsWith("/")) {
      return !state.startsWith("//") && !state.startsWith("/\\");
    }
    try {
      URI uri = new URI(state);
      return uri.getHost() != null && HOSTS.contains(uri.getHost());
    } catch (URISyntaxException e) {
      return false;
    }
  }
}
"#,
            ),
            (
                "src/main/java/app/util/Paths.java",
                r#"
package app.util;

public final class Paths {
  public static void check(String path) {
    if (!path.matches("^[a-zA-Z0-9/_-]+$")) {
      throw new IllegalArgumentException("bad path");
    }
  }
}
"#,
            ),
        ],
    );
}
