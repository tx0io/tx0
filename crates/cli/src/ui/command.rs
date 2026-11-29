//! The `:` command line: commands by name, as in k9s, with completion of their names and of
//! their arguments (rule ids, paths, tiers, levels, groupings).

use super::input::Line;
use super::model::{Model, fuzzy, short_rule};

/// A command: its name, other names, what its argument is, and what it does.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Command {
    pub(crate) name: &'static str,
    pub(crate) aliases: &'static [&'static str],
    pub(crate) argument: Argument,
    pub(crate) about: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Argument {
    None,
    Rule,
    File,
    Tier,
    Level,
    Group,
    /// A theme or a pack.
    Pack,
    Depth,
    /// Optional: a section of the settings.
    Section,
}

pub(crate) const COMMANDS: &[Command] = &[
    Command { name: "overview", aliases: &["home", "o"], argument: Argument::None, about: "the overview" },
    Command {
        name: "security",
        aliases: &["sec"],
        argument: Argument::None,
        about: "security findings by rule",
    },
    Command {
        name: "reliability",
        aliases: &["bugs", "rel"],
        argument: Argument::None,
        about: "bugs by rule",
    },
    Command {
        name: "maintainability",
        aliases: &["smells", "maint"],
        argument: Argument::None,
        about: "code smells by rule",
    },
    Command {
        name: "performance",
        aliases: &["perf"],
        argument: Argument::None,
        about: "performance findings by rule",
    },
    Command { name: "packs", aliases: &[], argument: Argument::None, about: "all findings by pack" },
    Command { name: "themes", aliases: &[], argument: Argument::None, about: "all findings by theme" },
    Command {
        name: "pack",
        aliases: &[],
        argument: Argument::Pack,
        about: "the findings of a theme by pack, or of a pack by rule",
    },
    Command {
        name: "depth",
        aliases: &[],
        argument: Argument::Depth,
        about: "the findings of rules of one depth",
    },
    Command { name: "rules", aliases: &[], argument: Argument::None, about: "all findings by rule" },
    Command { name: "files", aliases: &[], argument: Argument::None, about: "all findings by file" },
    Command {
        name: "findings",
        aliases: &["all", "list"],
        argument: Argument::None,
        about: "every finding in a list",
    },
    Command { name: "rule", aliases: &[], argument: Argument::Rule, about: "the findings of a rule" },
    Command { name: "file", aliases: &[], argument: Argument::File, about: "the findings in a file" },
    Command {
        name: "new",
        aliases: &[],
        argument: Argument::None,
        about: "show only new findings, or all again",
    },
    Command {
        name: "fixable",
        aliases: &["fix"],
        argument: Argument::None,
        about: "show only findings with a fix, or all again",
    },
    Command { name: "level", aliases: &[], argument: Argument::Level, about: "the lowest level shown" },
    Command { name: "group", aliases: &[], argument: Argument::Group, about: "group this list differently" },
    Command { name: "tier", aliases: &[], argument: Argument::Tier, about: "check with another tier" },
    Command { name: "clear", aliases: &[], argument: Argument::None, about: "clear the filters" },
    Command {
        name: "settings",
        aliases: &["config", "set"],
        argument: Argument::Section,
        about: "every setting of tx0.toml",
    },
    Command {
        name: "recheck",
        aliases: &["r", "reload"],
        argument: Argument::None,
        about: "check everything again",
    },
    Command { name: "help", aliases: &["h", "?"], argument: Argument::None, about: "all keys" },
    Command { name: "quit", aliases: &["q", "exit"], argument: Argument::None, about: "leave tx0 ui" },
];

/// The command line with its completions.
#[derive(Clone, Debug, Default)]
pub(crate) struct Prompt {
    pub(crate) line: Line,
    /// Completions of the word being typed: what to insert, and a note beside it.
    pub(crate) candidates: Vec<(String, String)>,
    pub(crate) selected: Option<usize>,
}

/// How many completions are shown.
pub(crate) const SHOWN: usize = 8;

impl Prompt {
    /// Recomputes the completions for the current text.
    pub(crate) fn complete(&mut self, model: &Model, catalog_rules: &[String]) {
        let text = self.line.text.trim_start();
        self.selected = None;
        self.candidates = match text.split_once(' ') {
            None => {
                let mut scored: Vec<(i64, (String, String))> = COMMANDS
                    .iter()
                    .filter_map(|c| {
                        let best = std::iter::once(c.name)
                            .chain(c.aliases.iter().copied())
                            .filter_map(|n| {
                                let prefix = if n.starts_with(text) { 1000 } else { 0 };
                                fuzzy(text, n).map(|(s, _)| s + prefix)
                            })
                            .max()?;
                        Some((best, (c.name.to_owned(), c.about.to_owned())))
                    })
                    .collect();
                // Better matches first, and of equal ones the shorter name.
                scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.0.len().cmp(&b.1.0.len())));
                scored.into_iter().map(|(_, c)| c).collect()
            }
            Some((name, argument)) => {
                let argument = argument.trim();
                match find(name).map(|c| c.argument) {
                    Some(Argument::Rule) => {
                        let mut ids: Vec<(String, String)> = (0..model.rules.len() as u32)
                            .map(|i| (short_rule(model.rules.name(i)).to_owned(), "has findings".to_owned()))
                            .collect();
                        for id in catalog_rules {
                            let short = short_rule(id);
                            if !ids.iter().any(|(s, _)| s == short) {
                                ids.push((short.to_owned(), String::new()));
                            }
                        }
                        rank(argument, ids)
                    }
                    Some(Argument::File) => rank(
                        argument,
                        (0..model.files.len() as u32)
                            .map(|i| (model.files.name(i).to_owned(), String::new()))
                            .collect(),
                    ),
                    Some(Argument::Tier) => fixed(argument, &["default", "recommended", "strict", "all"]),
                    Some(Argument::Level) => fixed(argument, &["all", "warning", "error"]),
                    Some(Argument::Group) => fixed(
                        argument,
                        &[
                            "rule", "file", "theme", "pack", "area", "language", "level", "tier", "depth",
                            "new",
                        ],
                    ),
                    Some(Argument::Pack) => {
                        let names = tx0_config::packs::THEMES
                            .iter()
                            .map(|t| (t.name.to_owned(), t.description.to_owned()))
                            .chain(
                                tx0_config::packs::PACKS
                                    .iter()
                                    .map(|p| (p.id.to_owned(), p.description.to_owned())),
                            )
                            .collect();
                        rank(argument, names)
                    }
                    Some(Argument::Depth) => fixed(argument, &["fast", "project", "deep"]),
                    Some(Argument::Section) => fixed(
                        argument,
                        &["general", "packs", "rules", "overrides", "duplicates", "gate", "coverage"],
                    ),
                    _ => Vec::new(),
                }
            }
        };
        self.candidates.truncate(200);
    }

    /// Puts the selected completion, or the first, into the line.
    pub(crate) fn accept(&mut self) -> bool {
        let Some((text, _)) = self.candidates.get(self.selected.unwrap_or(0)).cloned() else { return false };
        let line = &self.line.text;
        let new = match line.trim_start().split_once(' ') {
            None => {
                let wants = find(&text).is_some_and(|c| c.argument != Argument::None);
                if wants { format!("{text} ") } else { text }
            }
            Some((name, _)) => format!("{name} {text}"),
        };
        if new == *line {
            return false;
        }
        self.line.set(&new);
        true
    }

    pub(crate) fn move_selection(&mut self, delta: isize) {
        let len = self.candidates.len().min(SHOWN);
        if len == 0 {
            return;
        }
        let at = self
            .selected
            .map_or(if delta > 0 { 0 } else { len - 1 }, |s| s.saturating_add_signed(delta).min(len - 1));
        self.selected = Some(at);
    }
}

/// Items that match `query`, best first; those with a note, such as rules that found
/// something here, before those without.
fn rank(query: &str, items: Vec<(String, String)>) -> Vec<(String, String)> {
    if query.is_empty() {
        return items;
    }
    let mut scored: Vec<(i64, (String, String))> = items
        .into_iter()
        .filter_map(|item| {
            let bonus = if item.1.is_empty() { 0 } else { 40 };
            fuzzy(query, &item.0).map(|(s, _)| (s + bonus, item))
        })
        .collect();
    scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    scored.into_iter().map(|(_, item)| item).collect()
}

fn fixed(query: &str, names: &[&str]) -> Vec<(String, String)> {
    rank(query, names.iter().map(|n| ((*n).to_owned(), String::new())).collect())
}

/// The command a name or alias stands for.
pub(crate) fn find(name: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.name == name || c.aliases.contains(&name))
}

#[cfg(test)]
mod tests {
    use super::{Prompt, find};
    use crate::ui::input::Line;
    use crate::ui::model::Model;

    #[test]
    fn names_and_completion() {
        assert_eq!(find("perf").unwrap().name, "performance");
        let model = Model::default();
        let mut prompt = Prompt { line: Line::new("sec"), ..Prompt::default() };
        prompt.complete(&model, &[]);
        assert_eq!(prompt.candidates[0].0, "security");
        assert!(prompt.accept());
        assert_eq!(prompt.line.text, "security");
        let mut prompt = Prompt { line: Line::new("ru"), ..Prompt::default() };
        prompt.complete(&model, &[]);
        assert_eq!(prompt.candidates[0].0, "rule");
        prompt.accept();
        assert_eq!(prompt.line.text, "rule ");
        prompt.complete(&model, &["tx0/go:self-assignment".into()]);
        prompt.line.insert("selfas");
        prompt.complete(&model, &["tx0/go:self-assignment".into()]);
        prompt.accept();
        assert_eq!(prompt.line.text, "rule go:self-assignment");
    }
}
