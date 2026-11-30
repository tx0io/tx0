//! `tx0 setup`: sets tx0 up for the coding agents, CI, pre-commit tools and editors found
//! in a repository and on the machine, and `tx0 setup --undo` takes it back.
//!
//! Detection ([`detect`]) finds what is there, the plan ([`plan`]) says per item which files
//! change and how, and the manifest ([`manifest`]) records what was written so that undo
//! can revert exactly that. `tx0 doctor` ([`doctor`]) checks the result.

mod content;
pub(crate) mod detect;
pub(crate) mod doctor;
mod manifest;
mod picker;
mod plan;

use std::fmt::Write as _;
use std::io::{self, BufRead, Write};
use std::path::Path;

use crate::clients::{self, Probe};
use crate::{Error, Target, take_all, take_flag, take_text};
use detect::Found;
use manifest::{Manifest, Undone};
use plan::{Cover, Item, State, shown};

pub(crate) const HELP: &str = "\
usage: tx0 setup [--yes] [--dry-run] [--user] [--client NAME]... [--skip ITEM]... [--root DIR]
       tx0 setup --undo

Finds the languages, the git host and CI, coding agents, editors and pre-commit tools of
the repository, shows a plan of the files it will write, and writes them: tool server and
hook entries for each agent, a Claude Code skill, a section in AGENTS.md, a CI workflow, a
pre-commit entry and editor configuration. Existing files are extended, never replaced,
and running it again changes nothing. What it wrote is recorded in .tx0/setup.json.
Files outside the repository, such as ~/.codex/config.toml, are written only with --user;
otherwise the plan lists them. `tx0 init --agents` does the same for the coding agents only.

options:
  --yes, -y      apply the plan without asking
  --dry-run      print the changes as a diff and write nothing
  --user         also write files outside the repository (in the home directory and the
                 configuration directories of agents and editors), which apply to every
                 project
  --client NAME  set up this coding agent instead of those found: claude, codex, cursor,
                 gemini, copilot, cline, windsurf, zed or aider; may be repeated
  --skip ITEM    leave out an item of the plan, by the name shown in brackets
  --undo         take back what setup wrote, as far as nobody changed it since
  --root DIR     the repository; by default the one around the current directory
";

/// `tx0 setup` with its arguments.
pub(crate) fn run(rest: &[&str], out: &mut dyn Write) -> Result<(), Error> {
    let mut rest = rest.to_vec();
    if rest.iter().any(|a| matches!(*a, "--help" | "-h")) {
        return write(out, HELP);
    }
    let yes = take_flag(&mut rest, "--yes") | take_flag(&mut rest, "-y");
    let dry_run = take_flag(&mut rest, "--dry-run");
    let undo = take_flag(&mut rest, "--undo");
    let user = take_flag(&mut rest, "--user");
    let skip = take_all(&mut rest, "--skip")?;
    let clients = take_all(&mut rest, "--client")?;
    let root = take_text(&mut rest, "--root")?;
    if let Some(extra) = rest.first() {
        return Err(Error::Usage(format!("unknown argument for setup: {extra}")));
    }
    let root = Target::find(&[], root)?.root;
    if undo {
        return undo_setup(&root, out);
    }
    let interactive = !yes && !dry_run && tx0_sys::term::is_interactive();
    let cover = Cover { agents_only: false, user_files: user };
    setup(&root, &Options { yes, dry_run, interactive, skip: &skip, clients: &clients, cover }, out)
}

/// `tx0 init --agents`: `tx0 setup --yes` for the coding agents only, which leaves files
/// outside the repository alone unless `user` is set.
pub(crate) fn agents(
    root: &Path,
    clients: &[&str],
    dry_run: bool,
    user: bool,
    out: &mut dyn Write,
) -> Result<(), Error> {
    let cover = Cover { agents_only: true, user_files: user };
    setup(root, &Options { yes: true, dry_run, interactive: false, skip: &[], clients, cover }, out)
}

struct Options<'a> {
    yes: bool,
    dry_run: bool,
    interactive: bool,
    skip: &'a [&'a str],
    /// The coding agents named with `--client`; those found when empty.
    clients: &'a [&'a str],
    cover: Cover,
}

/// Offers setup when `tx0` runs without arguments on a terminal in a repository that has
/// none. Returns whether it did.
pub(crate) fn offer(out: &mut dyn Write) -> Result<bool, Error> {
    let Ok(target) = Target::find(&[], None) else { return Ok(false) };
    let root = target.root;
    if !root.join(".git").exists() || root.join(manifest::FILE).exists() || !tx0_sys::term::is_interactive() {
        return Ok(false);
    }
    write(out, "tx0 is not set up in this repository yet. Set it up now? [Y/n] ")?;
    out.flush().map_err(Error::output)?;
    let mut answer = String::new();
    io::stdin().lock().read_line(&mut answer).map_err(|e| Error::Io("<stdin>".into(), e))?;
    if !matches!(answer.trim(), "" | "y" | "Y" | "yes") {
        write(out, "Run `tx0 setup` any time; `tx0 help` lists every command.\n")?;
        return Ok(true);
    }
    let cover = Cover { agents_only: false, user_files: false };
    let options = Options { yes: false, dry_run: false, interactive: true, skip: &[], clients: &[], cover };
    setup(&root, &options, out)?;
    Ok(true)
}

fn write(out: &mut dyn Write, text: &str) -> Result<(), Error> {
    out.write_all(text.as_bytes()).map_err(Error::output)
}

fn setup(root: &Path, options: &Options<'_>, out: &mut dyn Write) -> Result<(), Error> {
    let mut found = detect::detect(Probe::of_environment(root));
    if !options.clients.is_empty() {
        found.clients = options
            .clients
            .iter()
            .map(|id| {
                clients::by_id(id).ok_or_else(|| {
                    let known: Vec<&str> = clients::CLIENTS.iter().map(|c| c.id).collect();
                    Error::Usage(format!("unknown client `{id}`; known: {}", known.join(", ")))
                })
            })
            .collect::<Result<_, _>>()?;
    }
    let mut manifest = Manifest::load(root)?;
    let mut items = plan::plan(&found, &manifest, options.cover);
    for key in options.skip {
        if !items.iter().any(|i| i.key == *key) {
            let keys: Vec<&str> = items.iter().map(|i| i.key).collect();
            return Err(Error::Usage(format!("no item `{key}` in the plan; it has {}", keys.join(", "))));
        }
    }
    items.retain(|i| !options.skip.contains(&i.key));
    write(out, &found_text(&found))?;
    if options.cover.agents_only && found.clients.is_empty() {
        let known: Vec<&str> = clients::CLIENTS.iter().map(|c| c.id).collect();
        return write(
            out,
            &format!("no coding agent found; name one with --client ({})\n", known.join(", ")),
        );
    }
    let todo: Vec<usize> = (0..items.len()).filter(|&i| items[i].state == State::Todo).collect();
    write(out, &plan_text(&items, &found, !options.interactive))?;
    if options.dry_run {
        for &i in &todo {
            for change in &items[i].changes {
                let name = display(root, &change.path);
                let diff = tx0_diagnostics::unified_diff(
                    &name,
                    change.before.as_deref().unwrap_or(""),
                    &change.after,
                    3,
                );
                write(out, &format!("\n{diff}"))?;
            }
        }
        return write(out, "\nNothing was written (--dry-run).\n");
    }
    if todo.is_empty() {
        return write(out, &summary(&items, &[], &found));
    }
    let chosen: Vec<usize> = if options.interactive {
        let rows = todo
            .iter()
            .map(|&i| picker::Row { title: row_title(&items[i]), detail: files_of(root, &items[i]) })
            .collect();
        write(out, "\n")?;
        match picker::pick(rows, out).map_err(|e| Error::Io("<terminal>".into(), e))? {
            Some(chosen) => todo.iter().zip(chosen).filter(|(_, c)| *c).map(|(i, _)| *i).collect(),
            None => return write(out, "Nothing was written.\n"),
        }
    } else if options.yes {
        todo.clone()
    } else {
        return write(
            out,
            "\nNothing was written. Run `tx0 setup --yes` to apply the plan, or `tx0 setup --dry-run` to see the changes.\n",
        );
    };
    let mut problems = Vec::new();
    let mut applied = Vec::new();
    for &i in &chosen {
        let item = &items[i];
        let mut ok = true;
        for change in &item.changes {
            if let Err(problem) = manifest::write(change, &mut manifest) {
                problems.push(problem);
                ok = false;
            }
        }
        if ok {
            manifest.record_item(item.key);
            applied.push(i);
        }
    }
    if !manifest.is_empty() {
        manifest.save(root)?;
    }
    write(out, "\n")?;
    for &i in &applied {
        for change in &items[i].changes {
            let verb = if change.before.is_none() { "created" } else { "changed" };
            write(out, &format!("{verb} {}\n", display(root, &change.path)))?;
        }
    }
    for problem in &problems {
        write(out, &format!("not written: {problem}\n"))?;
    }
    write(out, &summary(&items, &applied, &found))
}

/// The line that says what was found.
fn found_text(found: &Found) -> String {
    let mut parts = Vec::new();
    parts.push(if found.languages.is_empty() {
        "no files tx0 checks yet".to_owned()
    } else {
        found.languages.join(", ")
    });
    if let Some(host) = found.host {
        parts.push(host.name().to_owned());
    }
    let mut ci: Vec<&str> = found.ci.iter().map(|h| h.ci()).collect();
    ci.dedup();
    if !ci.is_empty() {
        parts.push(ci.join(", "));
    }
    let clients: Vec<&str> = found.clients.iter().map(|c| c.name).collect();
    parts.push(if clients.is_empty() { "no coding agents".to_owned() } else { clients.join(", ") });
    let editors: Vec<&str> = found.editors.iter().map(|e| e.name()).collect();
    if !editors.is_empty() {
        parts.push(editors.join(", "));
    }
    let hooks: Vec<&str> = found.hooks.iter().map(|h| h.name()).collect();
    if !hooks.is_empty() {
        parts.push(hooks.join(", "));
    }
    format!("tx0 setup in {}\nfound: {}\n", shown(&found.root), parts.join(" · "))
}

fn row_title(item: &Item) -> String {
    format!("{} [{}]", item.title, item.key)
}

/// The files of an item, each with whether it is new or changed.
fn files_of(root: &Path, item: &Item) -> Vec<String> {
    let mut lines: Vec<String> = item
        .changes
        .iter()
        .map(|c| {
            let how = if c.before.is_none() { "new" } else { "add to" };
            let outside = if c.path.starts_with(root) { "" } else { ", outside the repository" };
            format!("{} ({how}{outside}): {}", display(root, &c.path), c.what)
        })
        .collect();
    lines.extend(item.notes.iter().map(|n| format!("note: {n}")));
    lines
}

fn plan_text(items: &[Item], found: &Found, with_todo: bool) -> String {
    let mut text = String::new();
    let todo: Vec<&Item> = items.iter().filter(|i| i.state == State::Todo).collect();
    if with_todo && !todo.is_empty() {
        text.push_str("\nplan:\n");
        for item in &todo {
            let _ = writeln!(text, "  [x] {}", row_title(item));
            for line in files_of(&found.root, item) {
                let _ = writeln!(text, "        {line}");
            }
        }
    }
    let done: Vec<String> = items.iter().filter(|i| i.state == State::Done).map(row_title).collect();
    if !done.is_empty() {
        let _ = writeln!(text, "\nalready set up: {}", done.join(", "));
    }
    for item in items.iter().filter(|i| i.state == State::Blocked) {
        let _ = writeln!(text, "\nleft out: {}", row_title(item));
        for note in &item.notes {
            let _ = writeln!(text, "  {note}");
        }
    }
    text
}

/// What tx0 is set up for now, and what to do next.
fn summary(items: &[Item], applied: &[usize], found: &Found) -> String {
    let mut targets: Vec<&str> = items
        .iter()
        .enumerate()
        .filter(|(i, item)| item.state == State::Done || applied.contains(i))
        .filter_map(|(_, item)| item.target.as_deref())
        .collect();
    targets.dedup();
    let mut text = String::new();
    if targets.is_empty() {
        text.push_str("\ntx0 needs no setup here");
        if found.clients.is_empty() {
            text.push_str(" beyond running it: no coding agents, CI or editors were found");
        }
        text.push_str(".\n");
    } else {
        let _ = writeln!(text, "\ntx0 is set up for: {}.", targets.join(", "));
    }
    if !applied.is_empty() {
        text.push_str("Check it with `tx0 doctor`; `tx0 setup --undo` takes it back.\n");
    }
    text.push_str("try: tx0 check\n");
    text
}

/// A path for the output: relative inside the repository, `~/` under the home directory.
fn display(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).map_or_else(|_| shown(path), |p| p.to_string_lossy().replace('\\', "/"))
}

fn undo_setup(root: &Path, out: &mut dyn Write) -> Result<(), Error> {
    let manifest = Manifest::load(root)?;
    if manifest.is_empty() {
        return write(out, "tx0 setup wrote nothing here; nothing to undo.\n");
    }
    for (path, undone) in manifest::undo(root, &manifest) {
        let name = display(root, &path);
        let line = match undone {
            Undone::Restored => format!("restored {name}"),
            Undone::Removed => format!("removed {name}"),
            Undone::Extracted => format!("took the tx0 entry out of {name}, which changed since"),
            Undone::Kept(why) => format!("left {name} alone: {why}"),
            Undone::Missing => format!("{name} is gone already"),
        };
        write(out, &format!("{line}\n"))?;
    }
    write(out, "tx0 setup is undone.\n")
}

#[cfg(test)]
mod tests {
    use super::content::plugin_files;
    use crate::jsonc;
    use std::path::Path;

    /// The plugin in `packaging/claude-plugin` carries the skill, server and hook that setup
    /// writes; `TX0_UPDATE_SNAPSHOTS=1` writes it again after a change.
    #[test]
    fn the_claude_code_plugin_matches_what_setup_writes() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/claude-plugin");
        for (path, text) in plugin_files() {
            let text = text.as_str();
            if Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
                jsonc::parse(text).unwrap_or_else(|e| panic!("{path}: {e}"));
                assert!(tx0_json::parse(text).is_ok(), "{path} is strict JSON");
            }
            tx0_testkit::snapshot_at(
                &dir.join(path),
                text,
                std::env::var_os("TX0_UPDATE_SNAPSHOTS").is_some(),
            );
        }
    }
}
