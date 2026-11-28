//! The `[server]` table of `tx0.toml`: where `tx0 push` sends reports and how much source
//! code they may carry.

use tx0_toml::{Item, Position};

use crate::closest;
use crate::config::{ConfigError, unknown_keys};

/// How much source code a report may carry, from least to most.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnippetLevel {
    /// No source code.
    #[default]
    None,
    /// The lines of a finding and a few around them.
    Context,
    /// Every file that has a finding.
    FullFile,
}

impl SnippetLevel {
    pub const ALL: [Self; 3] = [Self::None, Self::Context, Self::FullFile];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Context => "context",
            Self::FullFile => "full_file",
        }
    }

    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|level| level.as_str() == name)
    }
}

/// The tx0 server of a project, from `[server]`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Server {
    /// The address of the server, such as `https://app.tx0.io`.
    pub url: Option<String>,
    /// The project on the server, `org/name`.
    pub project: Option<String>,
    /// The most source code a report may carry. The server's policy may allow less.
    pub snippets: SnippetLevel,
    /// Whether excerpts of security findings may be sent when both sides allow excerpts.
    pub security_snippets: bool,
    pub at: Option<Position>,
}

const SERVER_KEYS: [&str; 4] = ["url", "project", "snippets", "security_snippets"];

pub(crate) fn server(table: &Item<'_>, errors: &mut Vec<ConfigError>) -> Server {
    let mut out = Server { at: Some(table.position()), ..Server::default() };
    unknown_keys(table, &SERVER_KEYS, errors);
    let mut note = |r: Result<(), ConfigError>| {
        if let Err(e) = r {
            errors.push(e);
        }
    };
    if let Ok(Some(item)) = table.optional("url") {
        note(item.as_str().map_err(ConfigError::from).and_then(|url| {
            if url.starts_with("https://") || url.starts_with("http://") {
                out.url = Some(url.trim_end_matches('/').to_owned());
                Ok(())
            } else {
                Err(ConfigError::at(&item, "`url` in [server] must start with https://"))
            }
        }));
    }
    if let Ok(Some(item)) = table.optional("project") {
        note(item.as_str().map_err(ConfigError::from).and_then(|project| match project.split_once('/') {
            Some((org, name)) if !org.is_empty() && !name.is_empty() && !name.contains('/') => {
                out.project = Some(project.to_owned());
                Ok(())
            }
            _ => Err(ConfigError::at(&item, "`project` in [server] is `org/name`")),
        }));
    }
    if let Ok(Some(item)) = table.optional("snippets") {
        note(item.as_str().map_err(ConfigError::from).and_then(|name| {
            out.snippets = SnippetLevel::parse(name).ok_or_else(|| {
                let names = SnippetLevel::ALL.map(SnippetLevel::as_str);
                ConfigError::at(
                    &item,
                    format!("unknown snippets `{name}`, expected one of {}", names.join(", ")),
                )
                .suggest(closest(name, names))
            })?;
            Ok(())
        }));
    }
    if let Ok(Some(item)) = table.optional("security_snippets") {
        note(item.as_bool().map(|b| out.security_snippets = b).map_err(ConfigError::from));
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::{Config, SnippetLevel};

    #[test]
    fn reads_the_server_table() {
        let config = Config::parse(
            "[server]\nurl = \"https://app.tx0.io/\"\nproject = \"acme/app\"\nsnippets = \"context\"\nsecurity_snippets = true\n",
        )
        .unwrap();
        assert_eq!(config.server.url.as_deref(), Some("https://app.tx0.io"));
        assert_eq!(config.server.project.as_deref(), Some("acme/app"));
        assert_eq!((config.server.snippets, config.server.security_snippets), (SnippetLevel::Context, true));
        assert_eq!(Config::parse("").unwrap().server.snippets, SnippetLevel::None);
        let errors = Config::parse(
            "[server]\nurl = \"ftp://x\"\nproject = \"app\"\nsnippets = \"ful_file\"\nport = 1\n",
        )
        .unwrap_err();
        let text: Vec<String> = errors.iter().map(ToString::to_string).collect();
        assert_eq!(text.len(), 4, "{text:?}");
        assert!(text.iter().any(|e| e.contains("did you mean `full_file`")), "{text:?}");
    }
}
