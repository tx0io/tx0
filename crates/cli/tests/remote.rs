//! `tx0 login`, `whoami`, `logout` and `push` against a server on this machine that answers
//! as a tx0 server does, and records what it was sent.

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use common::{Project, Run, have_git, json, str_at};

/// One request as the server saw it.
#[derive(Clone, Debug)]
struct Seen {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: String,
}

impl Seen {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

type Answer = Box<dyn FnMut(&Seen) -> (u16, String) + Send>;

/// A server that answers each request with `answer` and keeps what it saw.
struct Server {
    url: String,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl Server {
    fn start(mut answer: Answer) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let Some(request) = read_request(&mut stream) else { continue };
                let (status, body) = answer(&request);
                log.lock().unwrap().push(request);
                let head = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body.as_bytes()));
            }
        });
        Self { url, seen }
    }

    fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

fn read_request(stream: &mut std::net::TcpStream) -> Option<Seen> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let (method, path) = (parts.next()?.to_owned(), parts.next()?.to_owned());
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        let (name, value) = line.split_once(':')?;
        headers.push((name.trim().to_owned(), value.trim().to_owned()));
    }
    let length: usize = headers
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    Some(Seen { method, path, headers, body: String::from_utf8_lossy(&body).into_owned() })
}

const TOKEN: &str = "tx0_user_ABCDEF234567";

/// The binary with its configuration directory in the project and tokens kept in a file.
fn tx0(project: &Project, args: &[&str]) -> Run {
    project
        .command()
        .args(args)
        .env("TX0_CONFIG_DIR", project.outside("config"))
        .env("TX0_CREDENTIALS", "file")
        .env_remove("TX0_TOKEN")
        .env_remove("TX0_SERVER")
        .env_remove("TX0_SIGNING_KEY")
        .output()
        .unwrap()
        .into()
}

fn me() -> String {
    r#"{"user":{"email":"ada@example.com","name":"Ada"},"orgs":[{"slug":"acme","role":"admin"}]}"#.to_owned()
}

#[test]
fn login_whoami_and_logout_follow_the_device_flow() {
    let polls = Arc::new(Mutex::new(0));
    let counted = Arc::clone(&polls);
    let server = Server::start(Box::new(move |seen| {
        match (seen.method.as_str(), seen.path.as_str()) {
        ("POST", "/api/v1/device/code") => (
            200,
            r#"{"device_code":"dev-1","user_code":"WXYZ-1234","verification_uri":"http://127.0.0.1/verify","interval":1,"expires_in":60}"#
                .to_owned(),
        ),
        ("POST", "/api/v1/device/token") => {
            let mut n = counted.lock().unwrap();
            *n += 1;
            if *n == 1 {
                (400, r#"{"error":"authorization_pending"}"#.to_owned())
            } else {
                (200, format!(r#"{{"access_token":"{TOKEN}","token_type":"bearer"}}"#))
            }
        }
        ("GET", "/api/v1/auth/me") => (200, me()),
        ("GET", "/api/v1/tokens") => (200, r#"{"items":[{"id":"t 1","prefix":"tx0_user_ABC"}]}"#.to_owned()),
        ("DELETE", "/api/v1/tokens/t%201") => (204, String::new()),
        _ => (404, r#"{"code":"not_found"}"#.to_owned()),
    }
    }));
    let project = Project::new();
    let url = server.url.clone();

    let login = tx0(&project, &["login", "--no-browser", &url]);
    assert_eq!(login.code, Some(0), "{login:?}");
    assert!(
        login.stdout.contains("WXYZ-1234") && login.stdout.contains("http://127.0.0.1/verify"),
        "{}",
        login.stdout
    );
    assert!(login.stdout.contains(&format!("logged in to {url} as ada@example.com")), "{}", login.stdout);
    assert!(login.stdout.contains("a file only you can read"), "{}", login.stdout);
    assert_eq!(*polls.lock().unwrap(), 2, "polled until approved");
    let seen = server.seen();
    let code = seen.iter().find(|s| s.path == "/api/v1/device/code").unwrap();
    assert!(code.body.contains(r#""scope":"read report:write""#), "{}", code.body);
    assert!(code.header("Authorization").is_none(), "no token before the login");
    let poll = seen.iter().find(|s| s.path == "/api/v1/device/token").unwrap();
    assert!(
        poll.body.contains("urn:ietf:params:oauth:grant-type:device_code") && poll.body.contains("dev-1")
    );
    let stored = std::fs::read_to_string(project.outside("config/credentials")).unwrap();
    assert!(stored.contains(TOKEN), "{stored}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(project.outside("config/credentials")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    // The server logged in to last is the default.
    let whoami = tx0(&project, &["whoami"]);
    assert_eq!(whoami.code, Some(0), "{whoami:?}");
    assert_eq!(whoami.stdout, format!("ada@example.com (Ada) on {url}\n  acme (admin)\n"));
    let me = server.seen().into_iter().rev().find(|s| s.path == "/api/v1/auth/me").unwrap();
    assert_eq!(me.header("Authorization"), Some(format!("Bearer {TOKEN}").as_str()));
    assert!(me.header("User-Agent").is_some_and(|ua| ua.starts_with("tx0/")));

    let logout = tx0(&project, &["logout"]);
    assert_eq!(logout.code, Some(0), "{logout:?}");
    assert_eq!(logout.stdout, format!("logged out of {url}: revoked the token and forgot it\n"));
    assert!(
        !std::fs::read_to_string(project.outside("config/credentials")).unwrap_or_default().contains(TOKEN)
    );
    assert!(server.seen().iter().any(|s| s.method == "DELETE" && s.path == "/api/v1/tokens/t%201"));
    assert_eq!(tx0(&project, &["logout"]).stdout, "not logged in\n");
    let after = tx0(&project, &["whoami", &url]);
    assert_eq!(after.code, Some(2), "{after:?}");
    assert!(after.stderr.contains("not logged in"), "{}", after.stderr);
}

#[test]
fn a_denied_login_and_a_rejected_token_say_what_to_do() {
    let server = Server::start(Box::new(|seen| match seen.path.as_str() {
        "/api/v1/device/code" => (
            200,
            r#"{"device_code":"d","user_code":"U","verification_uri":"http://127.0.0.1/v","interval":1}"#
                .to_owned(),
        ),
        "/api/v1/device/token" => (400, r#"{"error":"access_denied"}"#.to_owned()),
        _ => (401, r#"{"code":"unauthorized","message":"the token was revoked"}"#.to_owned()),
    }));
    let project = Project::new();
    let denied = tx0(&project, &["login", "--no-browser", &server.url]);
    assert_eq!(denied.code, Some(2), "{denied:?}");
    assert!(denied.stderr.contains("the login was denied"), "{}", denied.stderr);
    assert!(!project.outside("config/credentials").exists());

    let rejected: Run = project
        .command()
        .args(["whoami", &server.url])
        .env("TX0_CONFIG_DIR", project.outside("config"))
        .env("TX0_TOKEN", TOKEN)
        .output()
        .unwrap()
        .into();
    assert_eq!(rejected.code, Some(2), "{rejected:?}");
    assert!(
        rejected.stderr.contains("the server answered 401: the token was revoked"),
        "{}",
        rejected.stderr
    );
    assert!(rejected.stderr.contains(&format!("run `tx0 login {}`", server.url)), "{}", rejected.stderr);
}

#[test]
fn a_server_that_cannot_be_reached_is_an_error_that_names_it() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    drop(listener);
    let project = Project::new();
    let run = tx0(&project, &["login", "--no-browser", &url]);
    assert_eq!(run.code, Some(2), "{run:?}");
    assert!(run.stderr.contains(&url), "{}", run.stderr);
}

const GO_BAD: &str = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n";

/// A repository on branch `main` with one finding, committed.
fn repository() -> Option<Project> {
    if !have_git() {
        return None;
    }
    let project = Project::new();
    project.write("main.go", GO_BAD);
    project.git(&["init", "-q", "-b", "main"]);
    project.git(&["config", "user.name", "Test"]);
    project.git(&["config", "user.email", "test@example.com"]);
    project.git(&["add", "."]);
    project.git(&["commit", "-q", "-m", "first"]);
    Some(project)
}

/// `tx0 push` to the project `acme/app`, unless `extra` names another.
fn push(project: &Project, server: &Server, extra: &[&str]) -> Run {
    let mut args = vec!["push"];
    if !extra.contains(&"--project") {
        args.extend(["--project", "acme/app"]);
    }
    args.extend(extra);
    project
        .command()
        .args(&args)
        .env("TX0_CONFIG_DIR", project.outside("config"))
        .env("TX0_SERVER", &server.url)
        .env("TX0_TOKEN", TOKEN)
        .env_remove("TX0_SIGNING_KEY")
        .env_remove("GITHUB_ACTIONS")
        .env_remove("GITLAB_CI")
        .env_remove("BITBUCKET_BUILD_NUMBER")
        .env_remove("TF_BUILD")
        .output()
        .unwrap()
        .into()
}

#[test]
fn a_push_sends_a_signed_snapshot_then_deltas_and_falls_back_when_asked() {
    let Some(project) = repository() else { return };
    let base = Arc::new(Mutex::new(
        r#"{"snapshot_required":true,"reason":"first_push","policy":{"level":"none","source":"org"}}"#
            .to_owned(),
    ));
    let reports = Arc::new(Mutex::new(0u32));
    let (base_answer, report_count) = (Arc::clone(&base), Arc::clone(&reports));
    let server = Server::start(Box::new(move |seen| {
        if seen.path.starts_with("/api/v1/orgs/acme/projects/app/push-base?") {
            return (200, base_answer.lock().unwrap().clone());
        }
        if seen.method == "POST" && seen.path == "/api/v1/reports" {
            let mut n = report_count.lock().unwrap();
            *n += 1;
            let delta = seen.body.contains(r#""kind":"delta""#);
            return match *n {
                1 => (
                    201,
                    r#"{"analysis_id":"101","new":1,"fixed":0,"gate":{"passed":false,"failed":["findings 1 > 0"]},"url":"http://127.0.0.1/a/101"}"#
                        .to_owned(),
                ),
                2 if delta => (201, r#"{"analysis_id":"102","new":1,"fixed":0}"#.to_owned()),
                3 if delta => (409, r#"{"code":"snapshot_required"}"#.to_owned()),
                _ => (201, r#"{"analysis_id":"103","duplicate":true}"#.to_owned()),
            };
        }
        (404, String::new())
    }));

    let first = push(&project, &server, &[]);
    assert_eq!(first.code, Some(0), "{first:?}");
    let out = &first.stdout;
    assert!(out.contains(&format!("push to acme/app on {}", server.url)), "{out}");
    assert!(out.contains("branch main, commit "), "{out}");
    assert!(out.contains("snapshot of 1 finding (first push)"), "{out}");
    assert!(out.contains("signed with hmac-sha256"), "{out}");
    assert!(out.contains("source code: none (set by the organization)"), "{out}");
    assert!(out.contains("accepted as analysis 101: 1 new, 0 fixed; gate failed: findings 1 > 0"), "{out}");
    let seen = server.seen();
    let asked = seen.iter().find(|s| s.path.contains("/push-base?")).unwrap();
    assert!(asked.path.contains("branch=main") && asked.path.contains("tree_root=b3%3A"), "{}", asked.path);
    let sent = seen.iter().find(|s| s.path == "/api/v1/reports").unwrap();
    assert_eq!(sent.header("Content-Type"), Some("application/vnd.tx0.report+json"));
    // The signature is the HMAC of the body with the key derived from the token.
    let key = tx0_net::hmac_sha256(TOKEN.as_bytes(), b"tx0 report signing v1");
    let want = format!("hmac-sha256={}", tx0_net::hex(&tx0_net::hmac_sha256(&key, sent.body.as_bytes())));
    assert_eq!(sent.header("Tx0-Signature"), Some(want.as_str()));
    let report = json(&sent.body);
    assert_eq!(str_at(&report, "kind"), "snapshot");
    assert_eq!(str_at(&report, "project"), "acme/app");
    assert!(sent.body.contains("tx0/go:self-assignment"), "{}", sent.body);
    assert!(!sent.body.contains("x = x"), "no source code under a policy of none");

    // The server knows the set this machine pushed: the next push sends what changed.
    let digest = pushed_digest_of(&project, "101");
    *base.lock().unwrap() = format!(
        r#"{{"snapshot_required":false,"base":{{"analysis_id":"101","state_digest":"{digest}","commit":null}},"policy":{{"level":"none"}}}}"#
    );
    project.write("other.go", GO_BAD.replace("main()", "other()"));
    let second = push(&project, &server, &[]);
    assert_eq!(second.code, Some(0), "{second:?}");
    assert!(
        second.stdout.contains("delta against analysis 101: 1 added, 0 removed, 0 moved"),
        "{}",
        second.stdout
    );
    assert!(second.stdout.contains("accepted as analysis 102: 1 new, 0 fixed"), "{}", second.stdout);

    // A server that no longer has the base asks for a snapshot, which is sent at once.
    let digest = pushed_digest_of(&project, "102");
    *base.lock().unwrap() = format!(
        r#"{{"snapshot_required":false,"base":{{"analysis_id":"102","state_digest":"{digest}"}},"policy":{{"level":"none"}}}}"#
    );
    project.write("third.go", GO_BAD.replace("main()", "third()"));
    let third = push(&project, &server, &[]);
    assert_eq!(third.code, Some(0), "{third:?}");
    let posts: Vec<Seen> = server.seen().into_iter().filter(|s| s.path == "/api/v1/reports").collect();
    assert_eq!(posts.len(), 4);
    assert!(posts[2].body.contains(r#""kind":"delta""#) && posts[3].body.contains(r#""kind":"snapshot""#));
    assert!(third.stdout.contains("already accepted as analysis 103"), "{}", third.stdout);
}

/// The digest of the set pushed as analysis `id`.
fn pushed_digest_of(project: &Project, id: &str) -> String {
    let dir = project.cache().join("push");
    let state = std::fs::read_dir(&dir).unwrap().next().unwrap().unwrap().path();
    let text = std::fs::read_to_string(state.join(id)).unwrap();
    text.lines().next().unwrap().strip_prefix("tx0 pushed v1 ").unwrap().to_owned()
}

#[test]
fn a_dry_run_sends_nothing_and_errors_name_the_fix() {
    let Some(project) = repository() else { return };
    let server = Server::start(Box::new(|seen| {
        if seen.path.contains("/push-base?") {
            if seen.path.contains("/projects/missing/") {
                return (404, r#"{"code":"not_found"}"#.to_owned());
            }
            return (
                200,
                r#"{"snapshot_required":true,"max_bytes":10,"policy":{"level":"none"}}"#.to_owned(),
            );
        }
        (500, String::new())
    }));
    let dry: Run = project
        .command()
        .args(["push", "--project", "acme/app", "--dry-run"])
        .env("TX0_CONFIG_DIR", project.outside("config"))
        .env("TX0_SERVER", &server.url)
        .env_remove("TX0_TOKEN")
        .output()
        .unwrap()
        .into();
    assert_eq!(dry.code, Some(0), "{dry:?}");
    assert!(dry.stdout.contains("dry run: nothing was sent; the report would be:"), "{}", dry.stdout);
    assert!(dry.stdout.contains("signed with none"), "{}", dry.stdout);
    assert!(server.seen().is_empty(), "without a token the server is not asked: {:?}", server.seen());

    let too_large = push(&project, &server, &[]);
    assert_eq!(too_large.code, Some(2), "{too_large:?}");
    assert!(too_large.stderr.contains("the server accepts at most 10"), "{}", too_large.stderr);

    let missing = push(&project, &server, &["--project", "acme/missing"]);
    assert_eq!(missing.code, Some(2), "{missing:?}");
    assert!(missing.stderr.contains("check the project name"), "{}", missing.stderr);

    let malformed = push(&project, &server, &["--project", "acme"]);
    assert_eq!(malformed.code, Some(2), "{malformed:?}");
    assert!(malformed.stderr.contains("the project is ORG/NAME"), "{}", malformed.stderr);

    let anonymous: Run = project
        .command()
        .args(["push", "--project", "acme/app"])
        .env("TX0_CONFIG_DIR", project.outside("config"))
        .env("TX0_SERVER", &server.url)
        .env_remove("TX0_TOKEN")
        .output()
        .unwrap()
        .into();
    assert_eq!(anonymous.code, Some(2));
    assert!(anonymous.stderr.contains("not logged in to"), "{}", anonymous.stderr);
}

#[test]
fn a_detached_head_needs_a_branch_name() {
    let Some(project) = repository() else { return };
    project.git(&["checkout", "-q", "--detach"]);
    let server = Server::start(Box::new(|_| (200, r#"{"snapshot_required":true}"#.to_owned())));
    let run = push(&project, &server, &[]);
    assert_eq!(run.code, Some(2), "{run:?}");
    assert!(
        run.stderr.contains("HEAD is not on a branch; name the branch with --branch NAME"),
        "{}",
        run.stderr
    );
    let named = push(&project, &server, &["--branch", "release"]);
    assert!(server.seen().iter().any(|s| s.path.contains("branch=release")), "{named:?}");
}
