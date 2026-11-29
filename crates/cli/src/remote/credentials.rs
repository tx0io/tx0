//! Where `tx0 login` keeps tokens: the keychain of the system where its command line tool
//! is there and works (`secret-tool` of the freedesktop secret service, `security` on
//! macOS, the Windows credential vault through PowerShell), else a file only the user can
//! read in the configuration directory. Tokens are passed to those tools on standard input,
//! never as arguments, which other users could see.
//!
//! `servers` in the configuration directory lists the servers logged in to, the most recent
//! first, with where each token is; `credentials` holds the tokens kept in a file.
//! `TX0_CREDENTIALS=file` keeps tokens in the file even where a keychain is available.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Where a token is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Store {
    Keychain,
    File,
}

impl Store {
    pub(crate) fn describe(self) -> &'static str {
        match self {
            Self::Keychain => {
                if cfg!(target_os = "macos") {
                    "the macOS keychain"
                } else if cfg!(windows) {
                    "the Windows credential vault"
                } else {
                    "the secret service (secret-tool)"
                }
            }
            Self::File => "a file only you can read",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Keychain => "keychain",
            Self::File => "file",
        }
    }
}

/// The configuration directory of tx0: `TX0_CONFIG_DIR`, else the platform's.
pub(crate) fn config_dir() -> PathBuf {
    config_dir_in(&|name| env::var_os(name))
}

/// [`config_dir`] with the environment variables that `var` gives.
fn config_dir_in(var: &dyn Fn(&str) -> Option<std::ffi::OsString>) -> PathBuf {
    if let Some(dir) = var("TX0_CONFIG_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    if cfg!(windows)
        && let Some(dir) = var("APPDATA")
    {
        return PathBuf::from(dir).join("tx0");
    }
    if let Some(dir) = var("XDG_CONFIG_HOME").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir).join("tx0");
    }
    let home = var("HOME").or_else(|| var("USERPROFILE")).map_or_else(|| PathBuf::from("."), PathBuf::from);
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support/tx0")
    } else {
        home.join(".config/tx0")
    }
}

/// Whether `token` looks like a tx0 token. Only such tokens are stored or handed to tools.
pub(crate) fn well_formed(token: &str) -> bool {
    token.starts_with("tx0_")
        && token.len() < 200
        && token.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// The servers logged in to, the most recent first, with where their tokens are.
pub(crate) fn servers(dir: &Path) -> Vec<(String, Store)> {
    let text = fs::read_to_string(dir.join("servers")).unwrap_or_default();
    text.lines()
        .filter_map(|line| {
            let (url, store) = line.split_once('\t')?;
            let store = if store == "keychain" { Store::Keychain } else { Store::File };
            Some((url.to_owned(), store))
        })
        .collect()
}

/// The server of the most recent login.
pub(crate) fn default_server(dir: &Path) -> Option<String> {
    servers(dir).into_iter().next().map(|(url, _)| url)
}

/// The token stored for `url`.
pub(crate) fn load(dir: &Path, url: &str) -> Option<String> {
    let store = servers(dir).into_iter().find(|(u, _)| u == url).map(|(_, s)| s)?;
    let token = match store {
        Store::Keychain => keychain_load(url),
        Store::File => read_tokens(dir).into_iter().find(|(u, _)| u == url).map(|(_, t)| t),
    }?;
    well_formed(&token).then_some(token)
}

/// Stores the token of `url` and makes it the default server. Returns where it went.
pub(crate) fn save(dir: &Path, url: &str, token: &str) -> io::Result<Store> {
    if !well_formed(token) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "the server sent a token of an unknown form"));
    }
    fs::create_dir_all(dir)?;
    let forced_file = env::var("TX0_CREDENTIALS").is_ok_and(|v| v == "file");
    let store = if !forced_file && keychain_save(url, token) { Store::Keychain } else { Store::File };
    // Keep the file free of tokens that now live elsewhere, and the other way round.
    let mut tokens: Vec<(String, String)> = read_tokens(dir).into_iter().filter(|(u, _)| u != url).collect();
    if store == Store::File {
        tokens.insert(0, (url.to_owned(), token.to_owned()));
    }
    write_tokens(dir, &tokens)?;
    let mut list: Vec<(String, Store)> = servers(dir).into_iter().filter(|(u, _)| u != url).collect();
    list.insert(0, (url.to_owned(), store));
    write_servers(dir, &list)?;
    Ok(store)
}

/// Forgets the token of `url`. Returns whether there was one.
pub(crate) fn remove(dir: &Path, url: &str) -> io::Result<bool> {
    let list = servers(dir);
    let Some((_, store)) = list.iter().find(|(u, _)| u == url).cloned() else { return Ok(false) };
    if store == Store::Keychain {
        keychain_remove(url);
    }
    let tokens: Vec<(String, String)> = read_tokens(dir).into_iter().filter(|(u, _)| u != url).collect();
    write_tokens(dir, &tokens)?;
    let list: Vec<(String, Store)> = list.into_iter().filter(|(u, _)| u != url).collect();
    write_servers(dir, &list)?;
    Ok(true)
}

fn read_tokens(dir: &Path) -> Vec<(String, String)> {
    let text = fs::read_to_string(dir.join("credentials")).unwrap_or_default();
    text.lines().filter_map(|line| line.split_once('\t').map(|(u, t)| (u.to_owned(), t.to_owned()))).collect()
}

fn write_tokens(dir: &Path, tokens: &[(String, String)]) -> io::Result<()> {
    let path = dir.join("credentials");
    if tokens.is_empty() {
        return match fs::remove_file(&path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    let text: String = tokens.iter().flat_map(|(u, t)| [u.as_str(), "\t", t.as_str(), "\n"]).collect();
    write_private(&path, text.as_bytes())
}

fn write_servers(dir: &Path, list: &[(String, Store)]) -> io::Result<()> {
    let text: String = list.iter().flat_map(|(u, s)| [u.as_str(), "\t", s.name(), "\n"]).collect();
    write_private(&dir.join("servers"), text.as_bytes())
}

/// Writes a file only the user can read, replacing it whole.
fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temp = path.with_extension(format!("tmp{}", std::process::id()));
    let _ = fs::remove_file(&temp);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temp, path)
}

/// Runs a tool with `input` on standard input; its standard output if it succeeds.
fn run(program: &str, args: &[&str], input: &str) -> Option<String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    child.stdin.take()?.write_all(input.as_bytes()).ok()?;
    let output = child.wait_with_output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// A string for a single-quoted PowerShell literal.
fn ps_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

const PS_VAULT: &str = "$ErrorActionPreference='Stop'\n[void][Windows.Security.Credentials.PasswordVault,Windows.Security.Credentials,ContentType=WindowsRuntime]\n$v=New-Object Windows.Security.Credentials.PasswordVault\n";

fn powershell(script: &str) -> Option<String> {
    run("powershell.exe", &["-NoProfile", "-NonInteractive", "-Command", "-"], script)
}

fn keychain_save(url: &str, token: &str) -> bool {
    if cfg!(target_os = "macos") {
        // `security -i` reads commands on standard input; tokens and URLs need no quoting
        // beyond double quotes, as neither holds one.
        if url.contains('"') {
            return false;
        }
        let command =
            format!("add-generic-password -U -s tx0 -a \"{url}\" -l \"tx0 {url}\" -w \"{token}\"\n");
        run("security", &["-i"], &command).is_some() && keychain_load(url).as_deref() == Some(token)
    } else if cfg!(windows) {
        let (u, t) = (ps_quote(url), ps_quote(token));
        let script = format!(
            "{PS_VAULT}try {{ $v.Remove($v.Retrieve('tx0',{u})) }} catch {{}}\n$v.Add((New-Object Windows.Security.Credentials.PasswordCredential('tx0',{u},{t})))\n"
        );
        powershell(&script).is_some() && keychain_load(url).as_deref() == Some(token)
    } else {
        run("secret-tool", &["store", &format!("--label=tx0 {url}"), "service", "tx0", "server", url], token)
            .is_some()
            && keychain_load(url).as_deref() == Some(token)
    }
}

fn keychain_load(url: &str) -> Option<String> {
    let out = if cfg!(target_os = "macos") {
        run("security", &["find-generic-password", "-s", "tx0", "-a", url, "-w"], "")
    } else if cfg!(windows) {
        let script = format!(
            "{PS_VAULT}$c=$v.Retrieve('tx0',{})\n$c.RetrievePassword()\n[Console]::Out.Write($c.Password)\n",
            ps_quote(url)
        );
        powershell(&script)
    } else {
        run("secret-tool", &["lookup", "service", "tx0", "server", url], "")
    }?;
    let token = out.trim().to_owned();
    (!token.is_empty()).then_some(token)
}

fn keychain_remove(url: &str) {
    if cfg!(target_os = "macos") {
        let _ = run("security", &["delete-generic-password", "-s", "tx0", "-a", url], "");
    } else if cfg!(windows) {
        let _ = powershell(&format!("{PS_VAULT}$v.Remove($v.Retrieve('tx0',{}))\n", ps_quote(url)));
    } else {
        let _ = run("secret-tool", &["clear", "service", "tx0", "server", url], "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_store_round_trips() {
        let dir = std::env::temp_dir().join(format!("tx0-credentials-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        // Only the file functions are used, so the keychain is not touched.
        fs::create_dir_all(&dir).unwrap();
        write_tokens(&dir, &[("https://a".into(), "tx0_user_AAAA".into())]).unwrap();
        write_servers(&dir, &[("https://a".into(), Store::File), ("https://b".into(), Store::File)]).unwrap();
        assert_eq!(default_server(&dir).as_deref(), Some("https://a"));
        assert_eq!(load(&dir, "https://a").as_deref(), Some("tx0_user_AAAA"));
        assert_eq!(load(&dir, "https://b"), None);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(dir.join("credentials")).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        assert!(remove(&dir, "https://a").unwrap());
        assert!(!remove(&dir, "https://a").unwrap());
        assert_eq!(default_server(&dir).as_deref(), Some("https://b"));
        assert!(!dir.join("credentials").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_configuration_directory_follows_each_system() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| std::ffi::OsString::from(v))
        };
        let home = |rest: &str| PathBuf::from("/home/u").join(rest);
        // An explicit directory wins everywhere; an empty one counts as unset.
        assert_eq!(
            config_dir_in(&env(&[("TX0_CONFIG_DIR", "/x"), ("HOME", "/home/u")])),
            PathBuf::from("/x")
        );
        let platform = if cfg!(target_os = "macos") {
            home("Library/Application Support/tx0")
        } else {
            home(".config/tx0")
        };
        assert_eq!(config_dir_in(&env(&[("TX0_CONFIG_DIR", ""), ("HOME", "/home/u")])), platform);
        // APPDATA is the place on Windows and means nothing elsewhere.
        let with_appdata = config_dir_in(&env(&[("APPDATA", "/appdata"), ("HOME", "/home/u")]));
        if cfg!(windows) {
            assert_eq!(with_appdata, PathBuf::from("/appdata/tx0"));
        } else {
            assert_eq!(with_appdata, platform);
            assert_eq!(
                config_dir_in(&env(&[("XDG_CONFIG_HOME", "/xdg"), ("HOME", "/home/u")])),
                PathBuf::from("/xdg/tx0")
            );
            assert_eq!(config_dir_in(&env(&[("XDG_CONFIG_HOME", ""), ("HOME", "/home/u")])), platform);
        }
        // Without HOME the profile directory, and without either the current directory.
        assert_eq!(config_dir_in(&env(&[("USERPROFILE", "/home/u")])), platform);
        assert!(config_dir_in(&env(&[])).starts_with("."));
    }

    #[test]
    fn only_tx0_tokens_are_kept() {
        assert!(well_formed("tx0_user_ABCDEF234567"));
        assert!(!well_formed("tx0_user_AB\"; rm -rf /"));
        assert!(!well_formed("ghp_abc"));
        assert_eq!(ps_quote("it's"), "'it''s'");
    }
}
