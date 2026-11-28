//! `tx0 login`, `tx0 push` and `tx0 check --push` against a real tx0 server, started on a
//! free port for the test. Skipped when the server binary is not built: it is found in
//! `TX0_SERVER_BIN`, or in `server/target/release/tx0-server` next to the analyzer.

mod common;

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use common::{Project, Run};
use tx0_json::Value;
use tx0_net::{Request, Url};

const PASSWORD: &str = "a password for the test server";

fn server_binary() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("TX0_SERVER_BIN") {
        return Some(PathBuf::from(path)).filter(|p| p.is_file());
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|dir| dir.join("server/target/release/tx0-server"))
        .find(|path| path.is_file())
}

/// A running server that is stopped when dropped.
struct Server {
    child: Child,
    url: String,
    _data: tx0_testkit::TempDir,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Server {
    fn start(binary: &Path) -> Self {
        let data = tx0_testkit::TempDir::new();
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let child = Command::new(binary)
            .args(["serve", "--data-dir"])
            .arg(data.path())
            .args(["--listen", &format!("127.0.0.1:{port}")])
            .env("TX0_ADMIN_PASSWORD", PASSWORD)
            .env("TX0_LOG_FORMAT", "json")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let server = Self { child, url: format!("http://127.0.0.1:{port}"), _data: data };
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let ready = Url::parse(&format!("{}/readyz", server.url))
                .ok()
                .and_then(|url| tx0_net::send(&Request::new("GET", url)).ok())
                .is_some_and(|r| r.status == 200);
            if ready {
                return server;
            }
            assert!(Instant::now() < deadline, "the server did not start");
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// A browser session of the administrator, for what the console does.
struct Admin {
    base: String,
    cookie: String,
    csrf: String,
}

impl Admin {
    fn login(server: &Server) -> Self {
        let mut admin = Self { base: server.url.clone(), cookie: String::new(), csrf: String::new() };
        let response =
            admin.raw("POST", "/auth/login", &format!(r#"{{"email":"admin","password":"{PASSWORD}"}}"#));
        assert_eq!(response.status, 200, "{}", String::from_utf8_lossy(&response.body));
        let cookie = response
            .headers
            .iter()
            .filter(|(n, _)| n == "set-cookie")
            .find_map(|(_, v)| v.split(';').next().filter(|c| c.starts_with("tx0_session=")))
            .unwrap()
            .to_owned();
        let body = tx0_json::parse(&String::from_utf8_lossy(&response.body)).unwrap();
        body.get("csrf_token").and_then(Value::as_str).unwrap().clone_into(&mut admin.csrf);
        admin.cookie = cookie;
        admin
    }

    fn raw(&self, method: &'static str, path: &str, body: &str) -> tx0_net::Response {
        let url = Url::parse(&format!("{}/api/v1{path}", self.base)).unwrap();
        let mut request = Request::new(method, url).header("Accept", "application/json");
        if !self.cookie.is_empty() {
            request = request.header("Cookie", &self.cookie).header("X-CSRF-Token", &self.csrf);
        }
        if !body.is_empty() {
            request = request.body("application/json", body.as_bytes().to_vec());
        }
        tx0_net::send(&request).unwrap()
    }

    fn call(&self, method: &'static str, path: &str, body: &str) -> (u16, Value) {
        let response = self.raw(method, path, body);
        let text = String::from_utf8_lossy(&response.body);
        (response.status, tx0_json::parse(&text).unwrap_or(Value::Null))
    }
}

fn tx0(project: &Project, config: &Path, args: &[&str]) -> Run {
    command(project, config).args(args).output().unwrap().into()
}

/// The binary with its own configuration directory, tokens in a file, and nothing from CI.
fn command(project: &Project, config: &Path) -> Command {
    let mut command = project.command();
    command.env("TX0_CONFIG_DIR", config).env("TX0_CREDENTIALS", "file");
    for var in [
        "TX0_TOKEN",
        "TX0_SERVER",
        "TX0_SIGNING_KEY",
        "CI",
        "GITHUB_ACTIONS",
        "GITLAB_CI",
        "BITBUCKET_BUILD_NUMBER",
        "TF_BUILD",
    ] {
        command.env_remove(var);
    }
    command
}

fn commit(project: &Project, message: &str) {
    assert!(project.git(&["add", "-A"]));
    assert!(project.git(&["-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-qm", message]));
}

fn pushes(admin: &Admin) -> usize {
    let (status, list) = admin.call("GET", "/orgs/acme/projects/app/pushes", "");
    assert_eq!(status, 200, "{list:?}");
    list.get("items").and_then(Value::as_array).map_or(0, <[Value]>::len)
}

#[test]
fn logs_in_and_pushes_snapshots_and_deltas() {
    let Some(binary) = server_binary() else {
        eprintln!("skipped: no tx0-server binary (build ../server or set TX0_SERVER_BIN)");
        return;
    };
    let server = Server::start(&binary);
    let admin = Admin::login(&server);
    assert_eq!(admin.call("POST", "/orgs", r#"{"slug":"acme","name":"Acme"}"#).0, 201);
    assert_eq!(admin.call("POST", "/orgs/acme/projects", r#"{"slug":"app","default_branch":"main"}"#).0, 201);

    let project = Project::new();
    let config = project.outside("config");
    if !project.git(&["init", "-q", "-b", "main"]) {
        eprintln!("skipped: git is not installed");
        return;
    }
    project.write("tx0.toml", format!("[server]\nurl = \"{}\"\nproject = \"acme/app\"\n", server.url));
    project.write("a.go", "package a\n\nfunc F(x int) int {\n\tx = x\n\treturn x\n}\n");
    commit(&project, "one");

    // Device login, approved by the administrator as the console would.
    let mut login = command(&project, &config)
        .args(["login", &server.url, "--no-browser"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(login.stdout.take().unwrap()).lines();
    let mut seen = Vec::new();
    let code = loop {
        let Some(line) = lines.next() else {
            let mut stderr = String::new();
            std::io::Read::read_to_string(&mut login.stderr.take().unwrap(), &mut stderr).unwrap();
            panic!("login printed no code: {seen:?} {stderr}");
        };
        let line = line.unwrap();
        seen.push(line.clone());
        if seen.iter().rev().nth(2).is_some_and(|l| l.contains("enter the code")) {
            break seen[seen.len() - 1].trim().to_owned();
        }
    };
    assert!(code.len() >= 8 && code.contains('-'), "{seen:?}");
    let (status, request) = admin.call("GET", &format!("/device/{code}"), "");
    assert_eq!(status, 200, "{request:?}");
    let approve = format!(r#"{{"user_code":"{code}","approve":true}}"#);
    assert_eq!(admin.call("POST", "/device/approve", &approve).0, 204);
    let rest: Vec<String> = lines.map(Result::unwrap).collect();
    assert!(login.wait().unwrap().success(), "{seen:?} {rest:?}");
    assert!(rest.iter().any(|l| l.contains("logged in to") && l.contains("admin")), "{rest:?}");
    assert!(rest.iter().any(|l| l.contains("a file only you can read")), "{rest:?}");

    let whoami = tx0(&project, &config, &["whoami"]);
    assert_eq!(whoami.code, Some(0), "{whoami:?}");
    assert!(whoami.stdout.contains("admin") && whoami.stdout.contains("acme (owner)"), "{whoami:?}");

    // The first push is a snapshot of the last check.
    let check = tx0(&project, &config, &["check"]);
    assert_eq!(check.code, Some(1), "{check:?}");
    let first = tx0(&project, &config, &["push"]);
    assert_eq!(first.code, Some(0), "{first:?}");
    assert!(first.stdout.contains("push to acme/app on"), "{}", first.stdout);
    assert!(first.stdout.contains("branch main, commit "), "{}", first.stdout);
    assert!(first.stdout.contains("snapshot of 1 findings (first push)"), "{}", first.stdout);
    assert!(first.stdout.contains("signed with hmac-sha256"), "{}", first.stdout);
    assert!(first.stdout.contains("source code: none (set by the organization)"), "{}", first.stdout);
    assert!(
        first.stdout.contains("accepted as analysis") && first.stdout.contains(": 1 new, 0 fixed"),
        "{}",
        first.stdout
    );
    assert!(!first.stdout.contains("checking it"), "the last check was used: {}", first.stdout);

    // A new commit with one more finding goes as a delta, from `tx0 check --push`.
    project.write("b.go", "package a\n\nfunc G(y int) int {\n\ty = y\n\treturn y\n}\n");
    commit(&project, "two");
    let second = tx0(&project, &config, &["check", "--push"]);
    assert_eq!(second.code, Some(1), "the gate still fails: {second:?}");
    assert!(second.stderr.contains("delta against analysis"), "{}", second.stderr);
    assert!(second.stderr.contains("1 added, 0 removed, 0 moved; 2 findings after it"), "{}", second.stderr);
    assert!(second.stderr.contains(": 1 new, 0 fixed"), "{}", second.stderr);
    assert!(!second.stdout.contains("push to"), "the report on standard output stays clean");

    // The same tree and commit again: the server already has it.
    let again = tx0(&project, &config, &["push"]);
    assert_eq!(again.code, Some(0), "{again:?}");
    assert!(again.stdout.contains("already accepted as analysis"), "{}", again.stdout);

    // An uncommitted fix: the push checks the changed tree first.
    project.write("a.go", "package a\n\nfunc F(x int) int {\n\treturn x\n}\n");
    let before = pushes(&admin);
    let dry = tx0(&project, &config, &["push", "--dry-run"]);
    assert_eq!(dry.code, Some(0), "{dry:?}");
    assert!(dry.stdout.contains("checking it"), "{}", dry.stdout);
    assert!(dry.stdout.contains("with uncommitted changes"), "{}", dry.stdout);
    assert!(dry.stdout.contains("0 added, 1 removed"), "{}", dry.stdout);
    let (_, body) = dry.stdout.split_once("the report would be:\n").expect("the report is printed");
    let report = tx0_json::parse(body.trim()).unwrap();
    assert_eq!(report.get("format").and_then(Value::as_str), Some("tx0-report"));
    assert_eq!(report.get("kind").and_then(Value::as_str), Some("delta"));
    assert_eq!(report.get("git").and_then(|g| g.get("dirty")).and_then(Value::as_bool), Some(true));
    assert_eq!(report.get("snippets").and_then(Value::as_array).map(<[Value]>::len), Some(0));
    assert!(!body.contains("func F"), "no source code is sent");
    assert_eq!(pushes(&admin), before, "a dry run sends nothing");

    let third = tx0(&project, &config, &["push"]);
    assert_eq!(third.code, Some(0), "{third:?}");
    assert!(third.stdout.contains(": 0 new, 1 fixed"), "{}", third.stdout);
    assert_eq!(pushes(&admin), before + 1);

    let logout = tx0(&project, &config, &["logout"]);
    assert!(logout.stdout.contains("revoked the token"), "{logout:?}");
    let after = tx0(&project, &config, &["push"]);
    assert_eq!(after.code, Some(2), "{after:?}");
    assert!(after.stderr.contains("not logged in"), "{after:?}");
}
