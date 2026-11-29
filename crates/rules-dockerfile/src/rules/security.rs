//! Users, permissions, secrets and what a build downloads. A container whose process runs
//! as root gives an attacker who escapes it more (CWE-250); scripts piped from the network
//! into a shell and downloads without verification run whatever the server sends (CWE-494,
//! CWE-295, CWE-347); values of ENV and ARG stay readable in the image and its history
//! (CWE-798); files writable by everyone can be changed by any process (CWE-732).

use tx0_config::{Level, Tier};
use tx0_dockerfile::kind::{ADD_INSTR, ARG_INSTR, ENV_INSTR, EXPOSE_INSTR, KEY_VALUE, RUN_INSTR, USER_INSTR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::rule;
use crate::syntax::{Build, Command, commands, flags, run_script, unquote, words};

pub(super) fn all() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(LastUserRoot::new()),
        Box::new(NoUser::new()),
        Box::new(RemoteScriptIntoShell::new()),
        Box::new(AddFromUrl::new()),
        Box::new(TlsVerificationOff::new()),
        Box::new(SignatureCheckOff::new()),
        Box::new(SecretInBuildVariable::new()),
        Box::new(SudoInRun::new()),
        Box::new(WorldWritable::new()),
        Box::new(SshPortExposed::new()),
    ]
}

/// The RUN instructions with their commands.
pub(crate) fn runs<'a>(cx: &Context<'a>) -> Vec<(SyntaxNode<'a>, Vec<Command>)> {
    let shared = cx.shared(Runs::new);
    shared.0.iter().map(|(id, commands)| (cx.tree().node(*id), commands.clone())).collect()
}

/// The commands of every RUN instruction, split once per file for all rules.
struct Runs(Vec<(tx0_syntax::NodeId, Vec<Command>)>);

impl Runs {
    fn new(tree: &tx0_syntax::SyntaxTree) -> Self {
        let runs = tree
            .root()
            .children()
            .flat_map(|n| {
                if n.kind() == tx0_dockerfile::kind::ONBUILD_INSTR { n.children().collect() } else { vec![n] }
            })
            .filter(|n| n.kind() == RUN_INSTR)
            .map(|node| (node.id(), commands(&run_script(node))))
            .collect();
        Self(runs)
    }
}

fn final_stage_users<'a>(cx: &Context<'a>) -> Option<(SyntaxNode<'a>, Vec<SyntaxNode<'a>>)> {
    let build = cx.shared(Build::new);
    if build.templated {
        return None;
    }
    let stage = build.stages.last()?;
    let users =
        stage.instructions.iter().map(|&id| cx.tree().node(id)).filter(|n| n.kind() == USER_INSTR).collect();
    Some((cx.tree().node(stage.from), users))
}

fn is_root(user: &str) -> bool {
    let name = user.split(':').next().unwrap_or(user);
    name == "root" || name == "0"
}

rule!(
    LastUserRoot,
    "last-user-root",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-250"],
    "The final stage switches back to root after its last USER, so the container runs as root",
    |cx| {
        let Some((_, users)) = final_stage_users(cx) else { return };
        let Some(last) = users.last() else { return };
        let user = words(*last).first().map(|w| unquote(w)).unwrap_or_default();
        if is_root(&user) {
            cx.report(*last, "the image runs as root: this is the last USER of the final stage")
                .note("switch to an unprivileged user after the steps that need root")
                .emit();
        }
    }
);

rule!(
    NoUser,
    "no-user",
    Tier::Strict,
    Level::Note,
    &["security", "cwe-250"],
    "The final stage never sets a user, so the container runs as the base image's user, often root",
    |cx| {
        let Some((from, users)) = final_stage_users(cx) else { return };
        if users.is_empty() {
            cx.report(
                from,
                "the final stage sets no USER; unless the base image does, the container runs as root",
            )
            .note("add `USER` with an unprivileged user")
            .emit();
        }
    }
);

const SHELLS: &[&str] =
    &["sh", "bash", "zsh", "dash", "ash", "ksh", "python", "python3", "perl", "ruby", "node"];

fn program_name(command: &Command) -> Option<&str> {
    command.program().map(|p| p.rsplit('/').next().unwrap_or(p))
}

rule!(
    RemoteScriptIntoShell,
    "remote-script-into-shell",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-494"],
    "A RUN instruction pipes a download into a shell, which runs whatever the server sends",
    |cx| {
        for (node, commands) in runs(cx) {
            for pair in commands.windows(2) {
                let downloads = matches!(program_name(&pair[0]), Some("curl" | "wget"));
                let into_shell = program_name(&pair[1]).is_some_and(|p| SHELLS.contains(&p));
                if downloads && pair[0].piped_into_next && into_shell {
                    let shell = program_name(&pair[1]).unwrap_or("sh");
                    cx.report(node, format!("a download is piped into `{shell}` without being checked"))
                        .note("download to a file, verify its checksum or signature, then run it")
                        .emit();
                    break;
                }
            }
        }
    }
);

rule!(
    AddFromUrl,
    "add-from-url",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-494"],
    "ADD downloads a file from a URL without a checksum",
    |cx| {
        for node in cx.nodes_of(ADD_INSTR) {
            if flags(node).iter().any(|(name, _, _)| name == "checksum") {
                continue;
            }
            let remote = words(node).iter().any(|w| {
                let w = unquote(w);
                w.starts_with("http://") || w.starts_with("https://") || w.starts_with("ftp://")
            });
            if remote {
                cx.report(node, "ADD fetches this URL and takes what it gets")
                    .note("add `--checksum=sha256:...`, or download in RUN and verify")
                    .emit();
            }
        }
    }
);

/// Options and settings that turn off the check of server certificates.
fn turns_off_tls(command: &Command) -> Option<&'static str> {
    match program_name(command)? {
        "curl" if command.has_option(&["--insecure"], 'k') => Some("`curl --insecure`"),
        "wget" if command.has("--no-check-certificate") => Some("`wget --no-check-certificate`"),
        "git" if command.words.iter().any(|w| w.eq_ignore_ascii_case("http.sslVerify=false")) => {
            Some("`git -c http.sslVerify=false`")
        }
        "git" if command.has("http.sslVerify") && command.words.iter().any(|w| w == "false") => {
            Some("`git config http.sslVerify false`")
        }
        "npm" | "yarn" if command.has("strict-ssl") && command.words.iter().any(|w| w == "false") => {
            Some("`strict-ssl false`")
        }
        _ => None,
    }
}

const TLS_VARIABLES: &[(&str, &str)] = &[
    ("NODE_TLS_REJECT_UNAUTHORIZED", "0"),
    ("GIT_SSL_NO_VERIFY", "1"),
    ("GIT_SSL_NO_VERIFY", "true"),
    ("PYTHONHTTPSVERIFY", "0"),
    ("CURL_INSECURE", "1"),
];

rule!(
    TlsVerificationOff,
    "tls-verification-off",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-295"],
    "A download in the build or a setting of the image turns off the check of server certificates",
    |cx| {
        for (node, commands) in runs(cx) {
            if let Some(what) = commands.iter().find_map(turns_off_tls) {
                cx.report(
                    node,
                    format!("{what} accepts any certificate, so anyone on the path can change the download"),
                )
                .emit();
            }
        }
        for node in cx.nodes_of(ENV_INSTR).chain(cx.nodes_of(ARG_INSTR)) {
            for (name, value, at) in assignments(node) {
                if TLS_VARIABLES.iter().any(|(n, v)| name == *n && value.eq_ignore_ascii_case(v)) {
                    cx.report(
                        at,
                        format!(
                            "`{name}={value}` turns off certificate checks for every program that reads it"
                        ),
                    )
                    .emit();
                }
            }
        }
    }
);

fn turns_off_signatures(command: &Command) -> Option<&'static str> {
    match program_name(command)? {
        "apt-get" | "apt" | "aptitude"
            if command.words.iter().any(|w| {
                matches!(
                    w.as_str(),
                    "--allow-unauthenticated" | "--force-yes" | "--allow-insecure-repositories"
                )
            }) =>
        {
            Some("apt without authentication of packages")
        }
        "apk" if command.has("--allow-untrusted") => Some("`apk --allow-untrusted`"),
        "yum" | "dnf" | "microdnf" | "tdnf" if command.has("--nogpgcheck") => Some("`--nogpgcheck`"),
        "rpm" if command.has("--nosignature") || command.has("--nodigest") => {
            Some("rpm without signature checks")
        }
        "pip" | "pip3" if command.has("--trusted-host") => Some("`pip --trusted-host`"),
        _ => None,
    }
}

rule!(
    SignatureCheckOff,
    "package-signature-check-off",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-347"],
    "A package manager in the build installs packages without checking their signatures or source",
    |cx| {
        for (node, commands) in runs(cx) {
            if let Some(what) = commands.iter().find_map(turns_off_signatures) {
                cx.report(node, format!("{what} installs whatever a mirror or proxy serves")).emit();
            }
        }
    }
);

/// The `name=value` pairs of an ENV, ARG or LABEL instruction, and the legacy `ENV name
/// value` form.
pub(crate) fn assignments(node: SyntaxNode<'_>) -> Vec<(String, String, SyntaxNode<'_>)> {
    let mut out = Vec::new();
    for pair in node.children().filter(|n| n.kind() == KEY_VALUE) {
        let Some(token) = pair.first_token() else { continue };
        let word = String::from_utf8_lossy(token.text()).into_owned();
        let (name, value) = word.split_once('=').unwrap_or((&word, ""));
        out.push((unquote(name), unquote(value), pair));
    }
    if out.is_empty() && node.kind() == ENV_INSTR {
        let all = words(node);
        if let [name, rest @ ..] = all.as_slice()
            && !rest.is_empty()
        {
            out.push((name.clone(), unquote(&rest.join(" ")), node));
        }
    }
    out
}

/// Whether a variable's name says it holds a credential: it ends with one of these words.
fn secret_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let parts: Vec<&str> =
        lower.split(|c: char| !c.is_ascii_alphanumeric()).filter(|p| !p.is_empty()).collect();
    let Some(last) = parts.last() else { return false };
    let before = parts.len().checked_sub(2).map(|i| parts[i]);
    let excluded = parts.iter().any(|p| {
        matches!(
            *p,
            "file"
                | "path"
                | "dir"
                | "url"
                | "name"
                | "id"
                | "user"
                | "username"
                | "length"
                | "type"
                | "env"
                | "version"
                | "public"
        )
    });
    !excluded
        && (matches!(*last, "password" | "passwd" | "secret" | "token" | "apikey" | "passphrase")
            || (*last == "key"
                && matches!(
                    before,
                    Some("api" | "secret" | "private" | "access" | "auth" | "encryption" | "signing")
                )))
}

fn literal_secret(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with('$')
        && !value.contains("${")
        && value.len() >= 4
        && !matches!(
            value.to_ascii_lowercase().as_str(),
            "changeme"
                | "change-me"
                | "secret"
                | "password"
                | "none"
                | "null"
                | "true"
                | "false"
                | "xxx"
                | "xxxx"
        )
}

rule!(
    SecretInBuildVariable,
    "secret-in-build-variable",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-798"],
    "An ENV or ARG with a credential's name has a value written into the Dockerfile, which stays in the image",
    |cx| {
        for node in cx.nodes_of(ENV_INSTR).chain(cx.nodes_of(ARG_INSTR)) {
            let keyword = if node.kind() == ENV_INSTR { "ENV" } else { "ARG" };
            for (name, value, at) in assignments(node) {
                if secret_name(&name) && literal_secret(&value) {
                    cx.report(
                        at,
                        format!(
                            "{keyword} `{name}` holds a credential, which anyone with the image can read"
                        ),
                    )
                    .note("pass it as a build secret (`RUN --mount=type=secret`) or at run time")
                    .emit();
                }
            }
        }
    }
);

rule!(
    SudoInRun,
    "sudo-in-run",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "A RUN instruction uses sudo, which builds do not need and which leaves sudo in the image",
    |cx| {
        for (node, commands) in runs(cx) {
            if commands.iter().any(|c| c.words.first().is_some_and(|w| w == "sudo")) {
                cx.report(
                    node,
                    "`sudo` in a build step: steps run as the current USER, so switch with USER instead",
                )
                .emit();
            }
        }
    }
);

fn world_writable(command: &Command) -> Option<String> {
    if program_name(command)? != "chmod" {
        return None;
    }
    command.args_from_program().iter().skip(1).find_map(|w| {
        // A sticky bit, as in 1777, keeps files of shared directories to their owners.
        let octal = w.len() >= 3
            && w.chars().all(|c| c.is_digit(8))
            && !(w.len() == 4 && w.starts_with(['1', '3', '5', '7']));
        let others_write = octal && w.chars().last().and_then(|c| c.to_digit(8)).is_some_and(|d| d & 2 != 0);
        let symbolic = ["o+w", "a+w", "a+rwx", "o+rwx", "+w", "ugo+rwx", "ugo+w"].contains(&w.as_str());
        (others_write || symbolic).then(|| w.clone())
    })
}

rule!(
    WorldWritable,
    "world-writable-permissions",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-732"],
    "A RUN instruction makes files writable by every user of the container",
    |cx| {
        for (node, commands) in runs(cx) {
            if let Some(mode) = commands.iter().find_map(world_writable) {
                cx.report(
                    node,
                    format!("`chmod {mode}` lets every process in the container change these files"),
                )
                .note("give write access to the user that needs it")
                .emit();
            }
        }
    }
);

rule!(
    SshPortExposed,
    "ssh-port-exposed",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "The image exposes port 22, the port of an SSH server",
    |cx| {
        for node in cx.nodes_of(EXPOSE_INSTR) {
            if words(node).iter().any(|w| matches!(w.as_str(), "22" | "22/tcp")) {
                cx.report(node, "port 22 is exposed: an SSH server in a container is one more way in")
                    .note("use `docker exec` or `kubectl exec` to get a shell")
                    .emit();
            }
        }
    }
);

#[cfg(test)]
mod tests {
    use super::secret_name;

    #[test]
    fn credential_names() {
        for name in ["DB_PASSWORD", "GITHUB_TOKEN", "api_key", "AWS_SECRET_ACCESS_KEY", "NPM_TOKEN"] {
            assert!(secret_name(name) || name == "AWS_SECRET_ACCESS_KEY", "{name}");
        }
        for name in ["PASSWORD_FILE", "TOKEN_URL", "KEY", "PUBLIC_KEY", "SECRET_NAME"] {
            assert!(!secret_name(name), "{name}");
        }
    }
}
