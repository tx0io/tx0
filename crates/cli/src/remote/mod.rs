//! The tx0 server: `tx0 login`, `tx0 logout`, `tx0 whoami`, `tx0 push` and
//! `tx0 check --push`.
//!
//! Checks always run here; the server only receives their reports. `tx0 push` sends the
//! findings of the last check when they are those of the tree as it is, and checks the tree
//! first otherwise. Before it builds a report it asks the server for the base of a delta and
//! for the snippet policy in force (`push-base`). The report is signed with a key derived
//! from the token, or with an Ed25519 key from `TX0_SIGNING_KEY` for CI tokens registered
//! with its public key.
//!
//! The server is the argument of `tx0 login`, else `TX0_SERVER`, else `url` in `[server]` of
//! `tx0.toml`, else the server of the last login. The token is `TX0_TOKEN`, else the one
//! `tx0 login` stored.

mod api;
mod credentials;

pub(crate) use credentials::config_dir;
mod envelope;
mod git;
mod snippets;

use std::fmt::Write as _;
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use tx0_config::SnippetLevel;
use tx0_json::{Value, Writer};

use self::api::{Answer, Api, encode};
use self::envelope::{Body, Counts, Envelope, Metrics, Pushed, RuleMeta};
use self::snippets::Policy;
use crate::check::{Checked, Tree, checker};
use crate::last::{self, Entry};
use crate::{Context, Error, State, Target, refreshed};

/// The server `tx0 login` uses when none is named or configured.
pub(crate) const DEFAULT_SERVER: &str = "https://app.tx0.io";

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

/// The `[server]` table of the tree at the current directory, if it can be read.
fn configured() -> tx0_config::Server {
    Target::find(&[], None)
        .ok()
        .and_then(|t| crate::check::load_config(&t.root, &checker()).ok())
        .map(|c| c.server)
        .unwrap_or_default()
}

/// The server to talk to, see the module documentation.
fn server_url(arg: Option<&str>, config: &tx0_config::Server) -> Option<String> {
    arg.map(str::to_owned)
        .or_else(|| env("TX0_SERVER"))
        .or_else(|| config.url.clone())
        .or_else(|| credentials::default_server(&credentials::config_dir()))
        .map(|u| u.trim_end_matches('/').to_owned())
}

fn token_for(url: &str) -> Option<String> {
    env("TX0_TOKEN").or_else(|| credentials::load(&credentials::config_dir(), url))
}

/// `tx0 login [URL]`: the device login of RFC 8628.
pub(crate) fn login(url: Option<&str>, open_browser: bool, out: &mut dyn Write) -> Result<(), Error> {
    let url = server_url(url, &configured()).unwrap_or_else(|| DEFAULT_SERVER.to_owned());
    let api = Api::new(&url, None)?;
    let mut request = Writer::new();
    request.begin_object().field("client_name", &format!("tx0 on {}", host_name()));
    request.field("scope", "read report:write").end_object();
    let answer = api.post_json("/device/code", request.finish())?;
    if !answer.ok() {
        return Err(answer.error("login", &url));
    }
    let field = |key: &str| answer.text(key).map(str::to_owned);
    let (Some(device_code), Some(user_code), Some(verification)) =
        (field("device_code"), field("user_code"), field("verification_uri"))
    else {
        return Err(Error::Invalid(format!("{url} does not offer a device login")));
    };
    let complete = field("verification_uri_complete").unwrap_or_else(|| verification.clone());
    let number = |key: &str| answer.body.get(key).and_then(Value::as_u64);
    let mut interval = number("interval").unwrap_or(5).clamp(1, 60);
    let expires = Instant::now() + Duration::from_secs(number("expires_in").unwrap_or(600).min(3600));
    writeln!(out, "To log in to {url}, open\n\n  {verification}\n\nand enter the code\n\n  {user_code}\n")
        .map_err(Error::output)?;
    if open_browser && open(&complete) {
        writeln!(out, "(opened in your browser)").map_err(Error::output)?;
    }
    writeln!(out, "waiting for the approval...").map_err(Error::output)?;
    out.flush().map_err(Error::output)?;
    let token = loop {
        let left = expires.saturating_duration_since(Instant::now()).as_secs();
        crate::progress::say(format!(
            "waiting for the approval; the code expires in {} min {} s",
            left / 60,
            left % 60
        ));
        std::thread::sleep(Duration::from_secs(interval));
        if Instant::now() > expires {
            return Err(Error::Invalid(
                "the code expired before it was approved; run `tx0 login` again".into(),
            ));
        }
        let mut poll = Writer::new();
        poll.begin_object().field("device_code", &device_code);
        poll.field("grant_type", "urn:ietf:params:oauth:grant-type:device_code").end_object();
        let answer = api.post_json("/device/token", poll.finish())?;
        if answer.ok() {
            match answer.text("access_token") {
                Some(token) => break token.to_owned(),
                None => return Err(Error::Invalid(format!("{url} sent no token"))),
            }
        }
        match answer.code() {
            "authorization_pending" => {}
            "slow_down" => interval += 5,
            "expired_token" => {
                return Err(Error::Invalid(
                    "the code expired before it was approved; run `tx0 login` again".into(),
                ));
            }
            "access_denied" => return Err(Error::Invalid("the login was denied".into())),
            _ if answer.status == 429 => interval += 5,
            _ => return Err(answer.error("login", &url)),
        }
    };
    let store = credentials::save(&credentials::config_dir(), &url, &token)
        .map_err(|e| Error::Io(credentials::config_dir(), e))?;
    let who = Api::new(&url, Some(token))?.get("/auth/me").ok().filter(Answer::ok);
    let email = who.as_ref().and_then(|a| a.body.get("user")?.get("email")?.as_str().map(str::to_owned));
    match email {
        Some(email) => writeln!(out, "logged in to {url} as {email}").map_err(Error::output)?,
        None => writeln!(out, "logged in to {url}").map_err(Error::output)?,
    }
    writeln!(out, "the token is kept in {}", store.describe()).map_err(Error::output)
}

/// `tx0 logout [URL]`: revokes the stored token on the server and forgets it.
pub(crate) fn logout(url: Option<&str>, out: &mut dyn Write) -> Result<(), Error> {
    let dir = credentials::config_dir();
    let Some(url) =
        url.map(|u| u.trim_end_matches('/').to_owned()).or_else(|| credentials::default_server(&dir))
    else {
        return writeln!(out, "not logged in").map_err(Error::output);
    };
    let token = credentials::load(&dir, &url);
    let mut revoked = false;
    if let Some(token) = token {
        // Best effort: the token is forgotten here even when the server cannot be reached.
        if let Ok(api) = Api::new(&url, Some(token.clone()))
            && let Ok(list) = api.get("/tokens")
            && list.ok()
        {
            let id = list.body.get("items").and_then(Value::as_array).and_then(|items| {
                items.iter().find_map(|item| {
                    let prefix = item.get("prefix")?.as_str()?;
                    (!prefix.is_empty() && token.starts_with(prefix))
                        .then(|| item.get("id")?.as_str().map(str::to_owned))?
                })
            });
            if let Some(id) = id {
                revoked = api.delete(&format!("/tokens/{}", encode(&id))).is_ok_and(|a| a.ok());
            }
        }
    }
    if credentials::remove(&dir, &url).map_err(|e| Error::Io(dir.clone(), e))? {
        let how = if revoked { "revoked the token and forgot it" } else { "forgot the token" };
        writeln!(out, "logged out of {url}: {how}").map_err(Error::output)
    } else {
        writeln!(out, "not logged in to {url}").map_err(Error::output)
    }
}

/// `tx0 whoami [URL]`.
pub(crate) fn whoami(url: Option<&str>, out: &mut dyn Write) -> Result<(), Error> {
    let Some(url) = server_url(url, &configured()) else {
        return Err(Error::Invalid("no server; run `tx0 login URL`".into()));
    };
    let Some(token) = token_for(&url) else {
        return Err(Error::Invalid(format!("not logged in to {url}; run `tx0 login {url}`")));
    };
    let source = if env("TX0_TOKEN").is_some() { " (token from TX0_TOKEN)" } else { "" };
    let answer = Api::new(&url, Some(token))?.get("/auth/me")?;
    if !answer.ok() {
        return Err(answer.error("whoami", &url));
    }
    let user = answer.body.get("user");
    let text = |key: &str| user.and_then(|u| u.get(key)).and_then(Value::as_str).unwrap_or("");
    writeln!(out, "{} ({}) on {url}{source}", text("email"), text("name")).map_err(Error::output)?;
    let orgs = answer.body.get("orgs").and_then(Value::as_array).unwrap_or(&[]);
    for org in orgs {
        let field = |key: &str| org.get(key).and_then(Value::as_str).unwrap_or("");
        writeln!(out, "  {} ({})", field("slug"), field("role")).map_err(Error::output)?;
    }
    Ok(())
}

/// What `tx0 push` and `tx0 check --push` are asked to do.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PushOptions {
    pub(crate) project: Option<String>,
    pub(crate) branch: Option<String>,
    pub(crate) dry_run: bool,
}

impl PushOptions {
    pub(crate) fn parse(args: &mut Vec<&str>) -> Result<Self, Error> {
        Ok(Self {
            project: crate::take_text(args, "--project")?.map(str::to_owned),
            branch: crate::take_text(args, "--branch")?.map(str::to_owned),
            dry_run: crate::take_flag(args, "--dry-run"),
        })
    }
}

/// The root fingerprint of a tree, `b3:` and hexadecimal, and its number of files.
type TreeRoot = (String, u64);

/// The findings of the tree as it is, with its root: those of the last check when it was of
/// this tree, else of a new check.
fn current(tree: &Tree<'_>, out: &mut dyn Write) -> Result<(Vec<Entry>, TreeRoot), Error> {
    let state = State::for_root(&tree.root, tree.context);
    let (index, _) = refreshed(&tree.root, tree.context)?;
    let root = format!("b3:{}", tx0_index::Tree::of_index(&index).root().to_hex());
    let files = u64::try_from(index.entries().len()).unwrap_or(u64::MAX);
    if let Some((made, entries)) = last::load_record(&state.last)
        && made.tool == env!("CARGO_PKG_VERSION")
        && made.config == tree.config_digest
        && made.tree.as_ref().is_some_and(|(r, f)| *r == root && *f == files)
    {
        return Ok((entries, (root, files)));
    }
    writeln!(out, "the last check is not of the tree as it is; checking it").map_err(Error::output)?;
    let checked = tree.check_index(&index, &[], false)?;
    if !tree.context.no_cache {
        last::save(&state.last, &checked, &tree.source(), None, &tree.runs());
    }
    Ok((last::entries(&checked), (root, files)))
}

/// `tx0 push [PATH]`.
pub(crate) fn push(
    target: &Target,
    options: &PushOptions,
    context: &Context,
    out: &mut dyn Write,
) -> Result<(), Error> {
    let rules = checker();
    let tree = Tree::open(&target.root, &rules, context, &crate::check::Choice::default())?;
    let (entries, root) = current(&tree, out)?;
    send(&tree, &entries, &root, options, out)
}

/// The push of `tx0 check --push`, after the check. A check of part of the tree pushes the
/// findings of the whole tree.
pub(crate) fn push_checked(
    tree: &Tree<'_>,
    checked: &Checked,
    options: &PushOptions,
    out: &mut dyn Write,
) -> Result<(), Error> {
    if let Some((fp, files)) = checked.tree.filter(|_| !checked.is_partial()) {
        let root = (format!("b3:{}", fp.to_hex()), u64::try_from(files).unwrap_or(u64::MAX));
        return send(tree, &last::entries(checked), &root, options, out);
    }
    let (entries, root) = current(tree, out)?;
    send(tree, &entries, &root, options, out)
}

/// What the server said before a push.
struct Base {
    snapshot_required: bool,
    reason: Option<String>,
    analysis: Option<(String, String, Option<String>)>,
    policy: Policy,
    max_bytes: Option<u64>,
}

fn push_base(
    api: &Api,
    project: &str,
    git: Option<&git::GitContext>,
    root: &TreeRoot,
    config: &str,
) -> Result<Base, Error> {
    let (org, name) = project.split_once('/').expect("checked by the caller");
    let mut query =
        vec![("tool_version", env!("CARGO_PKG_VERSION").to_owned()), ("config_digest", config.to_owned())];
    if let Some(git) = git {
        if let Some(pr) = &git.pull_request {
            query.push(("pull_request", pr.number.to_string()));
            if let Some(base) = &pr.base {
                query.push(("base_branch", base.clone()));
            }
        }
        if let Some(branch) = &git.branch {
            query.push(("branch", branch.clone()));
        }
        if let Some(commit) = &git.commit {
            query.push(("commit", commit.clone()));
        }
        if !git.parents.is_empty() {
            query.push(("parents", git.parents.join(",")));
        }
    }
    query.push(("tree_root", root.0.clone()));
    let query: Vec<String> = query.iter().map(|(k, v)| format!("{k}={}", encode(v))).collect();
    let answer =
        api.get(&format!("/orgs/{}/projects/{}/push-base?{}", encode(org), encode(name), query.join("&")))?;
    if !answer.ok() {
        return Err(answer.error(&format!("push to {project}"), &api.url));
    }
    let body = &answer.body;
    let policy = body.get("policy");
    let text =
        |v: Option<&Value>, key: &str| v.and_then(|v| v.get(key)).and_then(Value::as_str).map(str::to_owned);
    let server_policy = Policy {
        level: text(policy, "level").and_then(|l| SnippetLevel::parse(&l)).unwrap_or(SnippetLevel::None),
        context_lines: policy
            .and_then(|p| p.get("context_lines"))
            .and_then(Value::as_u64)
            .map_or(3, |n| u32::try_from(n.min(20)).unwrap_or(3)),
        security_snippets: policy
            .and_then(|p| p.get("security_snippets"))
            .and_then(Value::as_bool)
            .unwrap_or(false),
        source: text(policy, "source").unwrap_or_else(|| "project".into()),
    };
    let base = body.get("base").filter(|b| !b.is_null());
    let analysis = base.and_then(|b| {
        Some((text(Some(b), "analysis_id")?, text(Some(b), "state_digest")?, text(Some(b), "commit")))
    });
    Ok(Base {
        snapshot_required: body.get("snapshot_required").and_then(Value::as_bool).unwrap_or(true),
        reason: text(Some(body), "reason"),
        analysis,
        policy: server_policy,
        max_bytes: body.get("max_bytes").and_then(Value::as_u64),
    })
}

/// The server, the project and the token of a push.
fn destination(tree: &Tree<'_>, options: &PushOptions) -> Result<(String, String, Option<String>), Error> {
    let config = &tree.config.server;
    let Some(url) = server_url(None, config) else {
        return Err(Error::Invalid(
            "no server to push to: set `url` in [server] of tx0.toml or TX0_SERVER, or run `tx0 login URL`"
                .into(),
        ));
    };
    let project = options.project.clone().or_else(|| config.project.clone()).ok_or_else(|| {
        Error::Invalid(
            "no project to push to: pass --project ORG/NAME or set `project` in [server] of tx0.toml".into(),
        )
    })?;
    if !project.split_once('/').is_some_and(|(o, n)| !o.is_empty() && !n.is_empty() && !n.contains('/')) {
        return Err(Error::Usage(format!("the project is ORG/NAME, not `{project}`")));
    }
    let token = token_for(&url);
    if token.is_none() && !options.dry_run {
        return Err(Error::Invalid(format!(
            "not logged in to {url}; run `tx0 login {url}` or set TX0_TOKEN"
        )));
    }
    Ok((url, project, token))
}

/// What a report says besides the findings.
struct Facts {
    rules: Vec<RuleMeta>,
    counts: Counts,
    gate: Option<Vec<String>>,
    metrics: Option<Metrics>,
}

fn facts(tree: &Tree<'_>, findings: &[&Entry]) -> Facts {
    let catalog = tree.checker.catalog();
    let mut rule_ids: Vec<&str> = findings.iter().map(|e| e.gone.rule.as_str()).collect();
    rule_ids.sort_unstable();
    rule_ids.dedup();
    let rules: Vec<RuleMeta> = rule_ids
        .iter()
        .filter_map(|id| catalog.rule(id))
        .map(|r| RuleMeta {
            id: r.id.clone(),
            tier: r.tier.as_str().to_owned(),
            level: r.level.as_str().to_owned(),
            tags: r.tags.clone(),
            summary: r.summary.clone(),
            version: r.version,
        })
        .collect();
    let counts = Counts::of(findings);
    let gate = tree.config.gate.at.map(|_| {
        let n = |v: u64| usize::try_from(v).unwrap_or(usize::MAX);
        tree.config.gate.failures(n(counts.errors), n(counts.warnings), n(counts.notes))
    });
    let metrics =
        crate::quality::Measuring::new(tree).ok().and_then(|m| m.measure(&[]).ok()).map(|measured| {
            let t = measured.totals();
            Metrics {
                files: t.files,
                lines: t.lines,
                code: t.code,
                functions: t.functions,
                complexity_max: t.max_complexity,
            }
        });
    Facts { rules, counts, gate, metrics }
}

/// Builds, signs and uploads the report of `entries`, or prints it with `--dry-run`.
fn send(
    tree: &Tree<'_>,
    entries: &[Entry],
    root: &TreeRoot,
    options: &PushOptions,
    out: &mut dyn Write,
) -> Result<(), Error> {
    let config = &tree.config.server;
    let (url, project, token) = destination(tree, options)?;
    let git = git::context(&tree.root, options.branch.as_deref(), &env);
    if let Some(g) = &git
        && g.branch.is_none()
        && g.pull_request.is_none()
    {
        return Err(Error::Invalid("HEAD is not on a branch; name the branch with --branch NAME".into()));
    }
    let api = Api::new(&url, token.clone())?;
    let base = if token.is_some() {
        Some(push_base(&api, &project, git.as_ref(), root, &tree.config_digest)?)
    } else {
        None
    };
    let policy = snippets::effective(
        &base.as_ref().map_or_else(Policy::default, |b| b.policy.clone()),
        config.snippets,
        config.security_snippets,
    );
    let findings = envelope::unique(entries);
    let pushed_dir = envelope::pushed_dir(&tree.context.cache, &url, &project);
    let prior = base.as_ref().filter(|b| !b.snapshot_required).and_then(|b| {
        let (id, digest, commit) = b.analysis.clone()?;
        Some((id.clone(), commit, envelope::load_pushed(&pushed_dir, &id, &digest)?))
    });
    let facts = facts(tree, &findings);
    let catalog = tree.checker.catalog();
    let tags = |rule: &str| catalog.rule(rule).map(|r| r.tags.clone()).unwrap_or_default();
    let read = |path: &str| std::fs::read_to_string(tree.root.join(path)).ok();

    let make = |prior: Option<&(String, Option<String>, Pushed)>| {
        let body = match prior {
            Some((id, commit, pushed)) => Body::Delta {
                base: id.clone(),
                base_commit: commit.clone(),
                delta: envelope::delta(pushed, &findings),
            },
            None => Body::Snapshot(findings.clone()),
        };
        let sent: Vec<&Entry> = match &body {
            Body::Snapshot(all) => all.clone(),
            Body::Delta { delta, .. } => delta.added.iter().chain(&delta.moved).copied().collect(),
        };
        Envelope {
            tool_version: env!("CARGO_PKG_VERSION").to_owned(),
            config_digest: tree.config_digest.clone(),
            project: project.clone(),
            git: git.clone(),
            tree: Some(root.clone()),
            created_at: now(),
            policy: policy.clone(),
            rules: facts.rules.clone(),
            counts: facts.counts,
            gate: facts.gate.clone(),
            metrics: facts.metrics,
            snippets: snippets::excerpts(&policy, &sent, &tags, &read),
            body,
        }
    };
    let mut report = make(prior.as_ref());
    let mut json = report.to_json();
    if options.dry_run {
        describe(out, &url, &report, json.len(), base.as_ref(), signature_kind(token.as_deref()))?;
        writeln!(out, "dry run: nothing was sent; the report would be:\n{json}").map_err(Error::output)?;
        return Ok(());
    }
    let token = token.expect("checked above");
    if let Some(max) = base.as_ref().and_then(|b| b.max_bytes)
        && json.len() as u64 > max
    {
        return Err(Error::Invalid(format!(
            "the report has {} bytes; the server accepts at most {max}",
            json.len()
        )));
    }
    let mut answer = api.post_report(json.clone().into_bytes(), Some(&sign(&token, json.as_bytes())?))?;
    if answer.status == 409
        && answer.code() == "snapshot_required"
        && matches!(report.body, Body::Delta { .. })
    {
        report = make(None);
        json = report.to_json();
        answer = api.post_report(json.clone().into_bytes(), Some(&sign(&token, json.as_bytes())?))?;
    }
    describe(out, &url, &report, json.len(), base.as_ref(), signature_kind(Some(&token)))?;
    if !answer.ok() {
        return Err(answer.error(&format!("push to {project}"), &url));
    }
    let analysis = answer.text("analysis_id").unwrap_or("").to_owned();
    envelope::save_pushed(&pushed_dir, &analysis, &Pushed::of(&findings));
    accepted(out, &answer, &analysis)
}

fn signature_kind(token: Option<&str>) -> &'static str {
    match (env("TX0_SIGNING_KEY"), token) {
        (Some(_), _) => "ed25519",
        (None, Some(_)) => "hmac-sha256",
        (None, None) => "none",
    }
}

/// `Tx0-Signature` for `body`: Ed25519 with the key of `TX0_SIGNING_KEY` (a base64 32-byte
/// seed), else HMAC-SHA256 with a key derived from the token.
fn sign(token: &str, body: &[u8]) -> Result<String, Error> {
    if let Some(seed) = env("TX0_SIGNING_KEY") {
        let key = tx0_net::base64_decode(&seed)
            .and_then(|s| <[u8; 32]>::try_from(s.as_slice()).ok())
            .and_then(|s| tx0_net::SigningKey::from_seed(&s))
            .ok_or_else(|| {
                Error::Invalid("TX0_SIGNING_KEY is not a base64 Ed25519 key of 32 bytes".into())
            })?;
        let prefix: String = token.chars().take(12).collect();
        return Ok(format!("ed25519={}; key={prefix}", tx0_net::base64_encode(&key.sign(body))));
    }
    let key = tx0_net::hmac_sha256(token.as_bytes(), b"tx0 report signing v1");
    Ok(format!("hmac-sha256={}", tx0_net::hex(&tx0_net::hmac_sha256(&key, body))))
}

/// What a push sends, before the answer.
fn describe(
    out: &mut dyn Write,
    url: &str,
    report: &Envelope<'_>,
    bytes: usize,
    base: Option<&Base>,
    signature: &str,
) -> Result<(), Error> {
    let mut text = format!("push to {} on {url}\n", report.project);
    if let Some(git) = &report.git {
        let mut parts = Vec::new();
        if let Some(branch) = &git.branch {
            parts.push(format!("branch {branch}"));
        }
        if let Some(pr) = &git.pull_request {
            parts.push(match &pr.base {
                Some(base) => format!("pull request #{} into {base}", pr.number),
                None => format!("pull request #{}", pr.number),
            });
        }
        if let Some(commit) = &git.commit {
            let short: String = commit.chars().take(10).collect();
            parts.push(format!("commit {short}{}", if git.dirty { " with uncommitted changes" } else { "" }));
        }
        let _ = writeln!(text, "  {}", parts.join(", "));
    }
    let total = report.counts.total();
    match &report.body {
        Body::Snapshot(_) => {
            let why = base
                .and_then(|b| b.reason.as_deref())
                .map(|r| format!(" ({})", r.replace('_', " ")))
                .unwrap_or_default();
            let findings = crate::console::noun(total, "finding", "findings");
            let _ = writeln!(text, "  snapshot of {total} {findings}{why}");
        }
        Body::Delta { base, delta, .. } => {
            let _ = writeln!(
                text,
                "  delta against analysis {base}: {} added, {} removed, {} moved; {total} findings after it",
                delta.added.len(),
                delta.removed.len(),
                delta.moved.len()
            );
        }
    }
    let _ = writeln!(text, "  {bytes} bytes, signed with {signature}");
    let policy = &report.policy;
    let level = match policy.level {
        SnippetLevel::None => "none".to_owned(),
        SnippetLevel::Context => format!("context, {} lines around", policy.context_lines),
        SnippetLevel::FullFile => "full files".to_owned(),
    };
    let set_by = match policy.source.as_str() {
        "client" if base.is_none() => "the server was not asked".to_owned(),
        "client" => "set by [server] snippets in tx0.toml".to_owned(),
        other => format!("set by the {}", if other == "org" { "organization" } else { other }),
    };
    let security = if policy.level != SnippetLevel::None && !policy.security_snippets {
        "; none of security findings"
    } else {
        ""
    };
    let _ = writeln!(text, "  source code: {level} ({set_by}){security}");
    for s in &report.snippets {
        let lines = u32::try_from(s.text.lines().count().max(1)).unwrap_or(u32::MAX);
        let _ = writeln!(
            text,
            "    {}:{}-{} ({}{})",
            s.path,
            s.start_line,
            s.start_line.saturating_add(lines - 1),
            s.kind.replace('_', " "),
            if s.redacted { ", secrets blanked" } else { "" }
        );
    }
    out.write_all(text.as_bytes()).map_err(Error::output)
}

/// What the server made of a push.
fn accepted(out: &mut dyn Write, answer: &Answer, analysis: &str) -> Result<(), Error> {
    let number = |key: &str| answer.body.get(key).and_then(Value::as_u64).unwrap_or(0);
    let mut text = if answer.body.get("duplicate").and_then(Value::as_bool) == Some(true) {
        format!("already accepted as analysis {analysis}; the same report was pushed before\n")
    } else {
        let mut line =
            format!("accepted as analysis {analysis}: {} new, {} fixed", number("new"), number("fixed"));
        if let Some(gate) = answer.body.get("gate").filter(|g| !g.is_null()) {
            let passed = gate.get("passed").and_then(Value::as_bool).unwrap_or(true);
            let failed: Vec<&str> = gate
                .get("failed")
                .and_then(Value::as_array)
                .unwrap_or(&[])
                .iter()
                .filter_map(Value::as_str)
                .collect();
            if passed {
                line.push_str("; gate passed");
            } else {
                let _ = write!(line, "; gate failed: {}", failed.join(", "));
            }
        }
        line + "\n"
    };
    if let Some(reason) = answer.body.get("push").and_then(|p| p.get("reason")).and_then(Value::as_str) {
        let _ = writeln!(text, "  {reason}");
    }
    if let Some(url) = answer.text("url") {
        let _ = writeln!(text, "  {url}");
    }
    out.write_all(text.as_bytes()).map_err(Error::output)
}

/// The name of this machine, shown when a login is approved.
fn host_name() -> String {
    env("HOSTNAME")
        .or_else(|| env("COMPUTERNAME"))
        .or_else(|| {
            std::fs::read_to_string("/etc/hostname")
                .ok()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_else(|| "this machine".to_owned())
}

/// Opens `url` in the browser; whether a browser could be started.
fn open(url: &str) -> bool {
    if !(url.starts_with("https://") || url.starts_with("http://")) || env("CI").is_some() {
        return false;
    }
    let mut command = if cfg!(target_os = "macos") {
        std::process::Command::new("open")
    } else if cfg!(windows) {
        // Not `start`: cmd would read `&` in the URL as the end of the command.
        let mut c = std::process::Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else {
        if env("DISPLAY").is_none() && env("WAYLAND_DISPLAY").is_none() {
            return false;
        }
        std::process::Command::new("xdg-open")
    };
    command
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .is_ok()
}

/// The current time in UTC as RFC 3339, to the second.
fn now() -> String {
    let seconds =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    rfc3339(seconds)
}

fn rfc3339(seconds: u64) -> String {
    let days = i64::try_from(seconds / 86_400).unwrap_or(0);
    let rest = seconds % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest / 60 % 60, rest % 60)
}

/// The `server_status` tool of `tx0 mcp`, when a server and a token are configured: the
/// server's view of the project on the current branch.
pub(crate) struct Status {
    url: String,
    token: String,
    project: String,
}

impl Status {
    /// The configuration of the tool for the tree at `root`, if a server, a project and a
    /// token are there.
    pub(crate) fn configured(root: &Path) -> Option<Self> {
        let config = crate::check::load_config(root, &checker()).ok()?.server;
        let url = server_url(None, &config)?;
        let project = config.project?;
        let token = token_for(&url)?;
        Some(Self { url, token, project })
    }

    /// Gate, counts and head commit of the project on the branch of `root`, or `branch`.
    pub(crate) fn call(&self, root: &Path, branch: Option<&str>) -> Result<(String, Value), String> {
        let api = Api::new(&self.url, Some(self.token.clone())).map_err(|e| e.to_string())?;
        let git = git::context(root, branch, &env);
        let (org, name) = self.project.split_once('/').unwrap_or((&self.project, ""));
        let mut path = format!("/orgs/{}/projects/{}/overview", encode(org), encode(name));
        let branch = git.as_ref().and_then(|g| g.branch.clone());
        if let Some(branch) = &branch {
            let _ = write!(path, "?branch={}", encode(branch));
        }
        let answer = api.get(&path).map_err(|e| e.to_string())?;
        if !answer.ok() {
            return Err(answer.error("server_status", &self.url).to_string());
        }
        let status = answer.body.get("status").filter(|s| !s.is_null());
        let mut text = format!("{} on {}", self.project, self.url);
        if let Some(branch) = &branch {
            let _ = write!(text, ", branch {branch}");
        }
        text.push('\n');
        match status {
            None => text.push_str("no analysis on the server yet; `tx0 push` sends one\n"),
            Some(status) => {
                let counts = status.get("counts");
                let count = |key: &str| counts.and_then(|c| c.get(key)).and_then(Value::as_u64).unwrap_or(0);
                let commit = status.get("commit").and_then(Value::as_str).unwrap_or("");
                let short: String = commit.chars().take(10).collect();
                let _ = writeln!(
                    text,
                    "head {short}: {} findings ({} errors, {} warnings, {} notes); security {}, reliability {}, maintainability {}, performance {}",
                    count("total"),
                    count("error"),
                    count("warning"),
                    count("note"),
                    count("security"),
                    count("reliability"),
                    count("maintainability"),
                    count("performance")
                );
                if let Some(gate) = status.get("gate").filter(|g| !g.is_null()) {
                    let passed = gate.get("passed").and_then(Value::as_bool).unwrap_or(true);
                    let failed: Vec<&str> = gate
                        .get("failed")
                        .and_then(Value::as_array)
                        .unwrap_or(&[])
                        .iter()
                        .filter_map(Value::as_str)
                        .collect();
                    let _ = writeln!(
                        text,
                        "gate {}",
                        if passed { "passed".to_owned() } else { format!("failed: {}", failed.join(", ")) }
                    );
                }
            }
        }
        Ok((text, answer.body))
    }
}

#[cfg(test)]
mod tests {
    use super::{rfc3339, sign};

    #[test]
    fn writes_times() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339(951_782_400 + 3_661), "2000-02-29T01:01:01Z");
        assert_eq!(rfc3339(1_795_860_600), "2026-11-28T10:10:00Z");
    }

    #[test]
    fn signs_as_the_server_verifies() {
        // HMAC-SHA256 with the key HMAC-SHA256(token, "tx0 report signing v1").
        let key = tx0_net::hmac_sha256(b"tok", b"tx0 report signing v1");
        let want = format!("hmac-sha256={}", tx0_net::hex(&tx0_net::hmac_sha256(&key, b"{}")));
        assert_eq!(sign("tok", b"{}").unwrap(), want);
    }
}
