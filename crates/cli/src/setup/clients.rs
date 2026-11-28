//! Where each coding agent reads its tool servers and hooks, and the entries tx0 needs
//! there.
//!
//! Project files are preferred, so that the configuration travels with the repository and
//! undo stays inside it. Clients that only read a file in the home directory get their
//! entry there. Every entry runs `tx0 mcp` without a path, so the server finds the project
//! from the directory the client starts it in, as the CLI does.

use std::path::PathBuf;

use super::detect::{Client, Found};
use super::jsonc::Json;
use super::manifest::Manifest;
use super::plan::{Builder, Item};

/// The hook for Claude Code: check every edited file and feed new findings back.
pub(crate) const CLAUDE_HOOK_COMMAND: &str = "tx0 hook";

fn server() -> Json {
    Json::object(&[("command", Json::str("tx0")), ("args", Json::Array(vec![Json::str("mcp")]))])
}

pub(crate) fn claude_hook() -> Json {
    Json::object(&[
        ("matcher", Json::str("Edit|MultiEdit|Write")),
        (
            "hooks",
            Json::Array(vec![Json::object(&[
                ("type", Json::str("command")),
                ("command", Json::str(CLAUDE_HOOK_COMMAND)),
            ])]),
        ),
    ])
}

/// The files of a client that hold tx0's entries, for `tx0 doctor`.
pub(crate) fn files(client: Client, found: &Found) -> Vec<PathBuf> {
    let root = &found.root;
    let places = &found.places;
    match client {
        Client::ClaudeCode => vec![root.join(".mcp.json"), root.join(".claude/settings.json")],
        Client::Codex => places.home_join(".codex/config.toml").into_iter().collect(),
        Client::Cursor => vec![root.join(".cursor/mcp.json")],
        Client::Gemini => vec![root.join(".gemini/settings.json")],
        Client::VsCode => vec![root.join(".vscode/mcp.json")],
        Client::Cline => places
            .vscode_user
            .as_ref()
            .map(|u| u.join("globalStorage/saoudrizwan.claude-dev/settings/cline_mcp_settings.json"))
            .into_iter()
            .collect(),
        Client::Windsurf => places.home_join(".codeium/windsurf/mcp_config.json").into_iter().collect(),
        Client::Zed => vec![root.join(".zed/settings.json")],
        Client::Aider => vec![root.join(".aider.conf.yml")],
    }
}

/// The item that sets up one client.
pub(crate) fn item(client: Client, found: &Found, manifest: &Manifest) -> Item {
    let files = files(client, found);
    let title = match client {
        Client::ClaudeCode => "Claude Code: tool server and post-edit hook",
        Client::Aider => "Aider: tx0 as the lint command after each edit",
        _ => "tool server",
    };
    let title =
        if title == "tool server" { format!("{}: tool server", client.name()) } else { title.to_owned() };
    let mut b = Builder::new(client.key(), title, Some(client.name()), manifest);
    let Some(first) = files.first() else {
        b.block(format!("{}: no home directory to write to", client.name()));
        return b.finish();
    };
    match client {
        Client::ClaudeCode => {
            b.json(first, &["mcpServers"], "tx0", &server());
            b.json_element(&files[1], &["hooks", "PostToolUse"], CLAUDE_HOOK_COMMAND, &claude_hook());
        }
        Client::Codex => {
            b.toml_table(
                first,
                "mcp_servers.tx0",
                "[mcp_servers.tx0]\ncommand = \"tx0\"\nargs = [\"mcp\"]\n",
            );
        }
        Client::Cursor | Client::Gemini | Client::Windsurf => {
            b.json(first, &["mcpServers"], "tx0", &server());
        }
        Client::VsCode => {
            let entry = Json::object(&[
                ("type", Json::str("stdio")),
                ("command", Json::str("tx0")),
                ("args", Json::Array(vec![Json::str("mcp")])),
            ]);
            b.json(first, &["servers"], "tx0", &entry);
        }
        Client::Cline => {
            let entry = Json::object(&[
                ("command", Json::str("tx0")),
                ("args", Json::Array(vec![Json::str("mcp")])),
                ("disabled", Json::Bool(false)),
            ]);
            b.json(first, &["mcpServers"], "tx0", &entry);
        }
        Client::Zed => {
            let entry = Json::object(&[
                ("source", Json::str("custom")),
                ("command", Json::str("tx0")),
                ("args", Json::Array(vec![Json::str("mcp")])),
            ]);
            b.json(first, &["context_servers"], "tx0", &entry);
        }
        Client::Aider => {
            // Aider runs the lint command with the edited files and shows its output to the
            // model when it fails, which is what `tx0 hook` does with new findings.
            let path = first.clone();
            match std::fs::read_to_string(&path) {
                Ok(text) if text.contains("tx0 hook") => {}
                Ok(text) if text.lines().any(|l| l.trim_start().starts_with("lint-cmd")) => b.block(format!(
                    "{} sets a lint-cmd already; add `tx0 hook` to it by hand",
                    super::plan::shown(&path)
                )),
                // A key of its own at the end, without the blank line `append` leaves.
                Ok(text) if text.ends_with('\n') => {
                    b.insert(&path, &text, text.len(), "lint-cmd: tx0 hook\n");
                }
                _ => b.append(&path, "lint-cmd: tx0 hook\n", |_| false),
            }
        }
    }
    if matches!(client, Client::Codex | Client::Cline | Client::Windsurf) {
        b.note(format!(
            "{} reads only its global configuration, so this applies to every project",
            client.name()
        ));
    }
    b.finish()
}
