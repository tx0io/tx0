//! `tx0 check`, and the checking that the other commands and the servers share with it.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Instant;

use std::sync::Arc;

use tx0_check::{Checker, Progress, Report, Request};
use tx0_config::packs::{self, Depth};
use tx0_config::{Config, Origin, ParamValue, Reason, Tier, resolve_rule};
use tx0_diagnostics::suppress::Baseline;
use tx0_diagnostics::{Finding, IdError, Position, Positions, finding_ids};
use tx0_fingerprint::Fingerprint;
use tx0_json::Value;
use tx0_rule::FileReport;
use tx0_store::{Cache, Config as StoreConfig};

use crate::changes::Base;
use crate::report::{self, Format, Options};
use crate::reuse;
use crate::{Context, Error, State, Target, timed, within, within_sorted};

pub(crate) const CONFIG_FILE: &str = "tx0.toml";

/// The baseline file when `tx0.toml` names none.
pub(crate) const BASELINE_FILE: &str = "tx0-baseline.txt";

/// The packs and rules that ship with tx0.
pub(crate) fn checker() -> Checker {
    with_overlays(Checker::new(packs()))
        .with_environment("c", tx0_c_rules::environment)
        .with_environment("cpp", tx0_cpp_rules::environment)
}

/// The packs and rules that ship with tx0, built once per process. A daemon builds them
/// before it serves, so the requests it forks start with them.
pub(crate) fn shared_checker() -> &'static Checker {
    static SHARED: OnceLock<Checker> = OnceLock::new();
    SHARED.get_or_init(checker)
}

/// The packs and rules that ship with tx0, for a server that checks the same files again
/// and again: analyses are kept in memory up to this many bytes.
pub(crate) fn server_checker() -> Checker {
    with_overlays(Checker::with_memory(packs(), SERVER_MEMORY))
        .with_environment("c", tx0_c_rules::environment)
        .with_environment("cpp", tx0_cpp_rules::environment)
}

/// `checker` with the overlays that ship with tx0, whose rules look at files whatever their
/// language.
fn with_overlays(checker: Checker) -> Checker {
    checker.with_overlay(tx0_secrets_rules::overlay())
}

fn packs() -> Vec<tx0_rule::LanguagePack> {
    let mut packs = vec![
        tx0_go_rules::pack(),
        tx0_python_rules::pack(),
        tx0_java_rules::pack(),
        tx0_c_rules::pack(),
        tx0_cpp_rules::pack(),
        tx0_php_rules::pack(),
        tx0_rust_rules::pack(),
        tx0_csharp_rules::pack(),
        tx0_kotlin_rules::pack(),
        tx0_html_rules::pack(),
        tx0_xml_rules::pack(),
    ];
    packs.extend(tx0_ts_rules::packs());
    packs.extend(tx0_sql_rules::packs());
    packs.extend(tx0_css_rules::packs());
    packs.extend([
        tx0_dockerfile_rules::pack(),
        tx0_yaml_rules::pack(),
        tx0_yaml_rules::json_pack(),
        tx0_terraform_rules::pack(),
        tx0_shell_rules::pack(),
    ]);
    packs
}

/// Whether some pack of this build analyzes the file at `path`. A refresh reads and hashes
/// only these files; the others are told apart by their metadata, which is what a tree full
/// of images, archives and generated data would otherwise spend most of a cold check on.
pub(crate) fn relevant(path: &str) -> bool {
    /// The extensions of a pack and the paths it leaves alone.
    type Handled = (&'static [&'static str], fn(&str) -> bool);
    static HANDLED: std::sync::OnceLock<Vec<Handled>> = std::sync::OnceLock::new();
    let Some((_, extension)) = path.rsplit_once('.') else { return false };
    HANDLED
        .get_or_init(|| packs().iter().map(|pack| (pack.extensions, pack.skips)).collect())
        .iter()
        .any(|(extensions, skips)| extensions.contains(&extension) && !skips(path))
}

/// How the commands walk and refresh a tree: by default, reading only the files that some
/// pack analyzes (see [`relevant`]).
pub(crate) fn index_options() -> tx0_index::Options {
    tx0_index::Options { relevant: Some(relevant), ..tx0_index::Options::default() }
}

/// What belongs to the tree at `root`, decided path by path, with the options of the index.
pub(crate) fn index_scope(root: &Path) -> tx0_index::Scope {
    tx0_index::Scope::new(root, index_options())
}

/// What a long-running server keeps of analyses in memory, at most.
const SERVER_MEMORY: usize = 64 << 20;

/// The store of the cache, if it is used: written where possible, read where the directory
/// cannot be written, and absent where it cannot be read or `--no-cache` says so.
pub(crate) fn open_cache(context: &Context) -> Option<Cache> {
    if context.no_cache {
        return None;
    }
    Cache::open(&context.cache.join("store"), store_config(context))
}

pub(crate) fn store_config(context: &Context) -> StoreConfig {
    let default = StoreConfig::default();
    let budget = context.cache_budget.unwrap_or_else(|| default_budget(default.budget, &context.cache));
    StoreConfig { budget, ..default }
}

/// The least budget the free space of the disk lowers the default to.
const LEAST_BUDGET: u64 = 512 << 20;

/// The budget when none is set: the store's default, but at most half of the space still
/// free on the disk of the cache (and not below [`LEAST_BUDGET`]), so that the cache gives
/// way on a disk that fills up.
fn default_budget(default: u64, cache: &Path) -> u64 {
    let free = cache.ancestors().find(|dir| dir.is_dir()).and_then(tx0_sys::disk::available);
    free.map_or(default, |free| default.min((free / 2).max(LEAST_BUDGET)))
}

/// `tx0 cache stats`: where the cache is and how large.
pub(crate) fn cache_stats(context: &Context) -> String {
    let dir = context.cache.join("store");
    let stats = tx0_store::SegmentReader::open(&dir).map(|r| r.stats()).unwrap_or_default();
    let budget = store_config(context).budget;
    let (trees, bytes) = crate::roots::size(&context.cache);
    format!(
        "{}\n{} objects in {} segments, {} of {}\nstate of {trees} {}: {} of {}\n",
        context.cache.display(),
        stats.objects,
        stats.segments,
        human_size(stats.bytes),
        human_size(budget),
        if trees == 1 { "tree" } else { "trees" },
        human_size(bytes),
        human_size(crate::roots::budget_of(budget)),
    )
}

/// `tx0 cache prune`: shrinks the store to the budget, keeping what was read since its
/// segments were written, and removes what crashes left behind.
pub(crate) fn cache_prune(context: &Context, budget: Option<u64>, out: &mut dyn Write) -> Result<(), Error> {
    let dir = context.cache.join("store");
    let io = |e| Error::Io(dir.clone(), e);
    let store = tx0_store::SegmentStore::open(&dir, store_config(context)).map_err(io)?;
    let before = store.stats();
    let budget = budget.unwrap_or(store_config(context).budget);
    store.verify().map_err(io)?;
    let collected = store.collect(budget).map_err(io)?;
    let after = store.stats();
    writeln!(
        out,
        "{} -> {}: removed {} segments and {} objects, kept {} that were used",
        human_size(before.bytes),
        human_size(after.bytes),
        collected.segments,
        collected.dropped,
        collected.kept
    )
    .map_err(Error::output)?;
    let removed =
        crate::roots::prune(&context.cache, crate::roots::budget_of(budget), std::time::SystemTime::now());
    let (trees, bytes) = crate::roots::size(&context.cache);
    writeln!(
        out,
        "state of trees: removed {} not used recently and {} files of interrupted writes, {}; {trees} kept, {}",
        removed.trees,
        removed.temporary,
        human_size(removed.bytes),
        human_size(bytes)
    )
    .map_err(Error::output)
}

/// What archives of the cache are labelled with: analyses are keyed by the version of tx0,
/// so those of another version would never be used.
fn archive_label() -> String {
    format!("tx0 {}", env!("CARGO_PKG_VERSION"))
}

/// `tx0 cache export FILE`: every object of the store in one archive, written to FILE, or
/// to standard output for `-`. The store is read front to back and not changed; reading
/// it this way does not count as use for pruning.
pub(crate) fn cache_export(context: &Context, file: &str, out: &mut dyn Write) -> Result<(), Error> {
    let dir = context.cache.join("store");
    let reader = tx0_store::SegmentReader::open(&dir).map_err(|e| Error::Io(dir.clone(), e))?;
    let write = |sink: &mut dyn Write| -> std::io::Result<tx0_store::Summary> {
        let mut archive = tx0_store::ArchiveWriter::new(
            std::io::BufWriter::with_capacity(1 << 20, sink),
            &archive_label(),
        )?;
        reader.for_each(|name, bytes| archive.add(name, bytes).map(drop))?;
        archive.finish().map(|(_, summary)| summary)
    };
    if file == "-" {
        return write(out).map(drop).map_err(Error::output);
    }
    let path = PathBuf::from(file);
    let summary =
        crate::atomic::replace_with(&path, false, |f| write(f)).map_err(|e| Error::Io(path.clone(), e))?;
    writeln!(out, "exported {} objects, {}, to {file}", summary.objects, human_size(summary.bytes))
        .map_err(Error::output)
}

/// `tx0 cache import FILE`: adds the objects of an archive to the store. The archive is
/// read twice: first to check all of it, so that a damaged or foreign file adds nothing,
/// then to add what the store lacks.
pub(crate) fn cache_import(context: &Context, file: &str, out: &mut dyn Write) -> Result<(), Error> {
    let path = PathBuf::from(file);
    let label = archive_label();
    let open = || fs::File::open(&path).map(|f| std::io::BufReader::with_capacity(1 << 20, f));
    let accept = |found: &str| {
        if found == label {
            Ok(())
        } else {
            Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("the archive was made by {found}, this is {label}; its analyses would not be used"),
            ))
        }
    };
    let io = |e| Error::Io(path.clone(), e);
    let checked = tx0_store::read_archive(open().map_err(io)?, accept, |_, _| Ok(())).map_err(io)?;
    let dir = context.cache.join("store");
    let store =
        tx0_store::SegmentStore::open(&dir, store_config(context)).map_err(|e| Error::Io(dir.clone(), e))?;
    let mut added = 0u64;
    let read = tx0_store::read_archive(open().map_err(io)?, accept, |name, bytes| {
        if !store.contains(name) {
            store.insert(name, bytes)?;
            added += 1;
        }
        Ok(())
    });
    // What was added before a failure is whole and stays.
    store.sync().map_err(|e| Error::Io(dir.clone(), e))?;
    let read = read.map_err(io)?;
    if read != checked {
        return Err(Error::Invalid(format!("{file} changed while it was imported")));
    }
    writeln!(
        out,
        "imported {} objects, {}, from {file}: {added} new, {} already in the cache",
        read.objects,
        human_size(read.bytes),
        read.objects - added
    )
    .map_err(Error::output)
}

fn human_size(bytes: u64) -> String {
    #[allow(clippy::cast_precision_loss)]
    let value = bytes as f64;
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.1} KiB", value / 1024.0),
        1_048_576..1_073_741_824 => format!("{:.1} MiB", value / 1_048_576.0),
        _ => format!("{:.1} GiB", value / 1_073_741_824.0),
    }
}

/// What the command line chooses besides `tx0.toml`: `--tier`, `--profile` and `--use`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Choice {
    pub(crate) tier: Option<Tier>,
    pub(crate) profile: Option<String>,
    /// The values of `--use`, each a list of items separated by commas.
    pub(crate) uses: Vec<String>,
    /// For `tx0 hook`, which takes `profile` of `[hook]` in place of `profile` when
    /// `--profile` does not name one.
    pub(crate) hook: bool,
    /// For the checks of an agent's own changes (the hook, `check_changed` of the tool
    /// server, `tx0 check --hints`), which add the security hints of
    /// [`Config::add_agent_hints`] where the command line chooses nothing.
    pub(crate) agent: bool,
}

impl Choice {
    /// Takes `--tier`, `--profile` and every `--use` out of `args`.
    pub(crate) fn parse(args: &mut Vec<&str>) -> Result<Self, Error> {
        let tier = crate::take_text(args, "--tier")?
            .map(|name| {
                Tier::parse(name).ok_or_else(|| {
                    Error::Usage(format!(
                        "unknown tier `{name}`, expected default, recommended, strict or all"
                    ))
                })
            })
            .transpose()?;
        let profile = crate::take_text(args, "--profile")?.map(str::to_owned);
        let uses: Vec<String> = crate::take_all(args, "--use")?.into_iter().map(str::to_owned).collect();
        let choice = Self { tier, profile, uses, hook: false, agent: false };
        // Mistakes are found here, before any work, and not only once tx0.toml is read.
        choice.apply(&mut Config::default())?;
        Ok(choice)
    }

    /// The choice of the hook of an agent: what `tx0.toml` says, with `profile` of `[hook]`
    /// in place of `profile` if it names one. By default the hook checks with the same
    /// configuration as `tx0 check`, the tool server and the gate.
    pub(crate) fn for_hook(self) -> Self {
        Self { hook: true, agent: true, ..self }
    }

    /// The choice of a check of an agent's own changes, as the hook checks them: with the
    /// security hints that the configuration allows.
    pub(crate) fn for_agent(self) -> Self {
        Self { agent: true, ..self }
    }

    /// Whether the command line chooses nothing that the security hints would change.
    fn chooses_nothing(&self) -> bool {
        self.profile.is_none() && self.tier.is_none() && self.uses.is_empty()
    }

    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The profile this choice puts in force over `profile` of `tx0.toml`, if any: that of
    /// `--profile`, or for the hook that of `[hook]`.
    fn profile_over<'c>(&'c self, config: &Config) -> Option<(&'c str, Option<tx0_toml::Position>)> {
        match (&self.profile, config.hook_profile) {
            (Some(profile), _) => Some((profile.as_str(), None)),
            (None, Some((name, at))) if self.hook => Some((name, Some(at))),
            _ => None,
        }
    }

    /// Changes `config` as the command line says.
    pub(crate) fn apply(&self, config: &mut Config) -> Result<(), Error> {
        if let Some((profile, at)) = self.profile_over(config) {
            config.use_profile(profile, at).map_err(Error::Usage)?;
        }
        if let Some(tier) = self.tier {
            config.override_tier(tier);
        }
        for items in &self.uses {
            config.apply_uses(items).map_err(Error::Usage)?;
        }
        if self.agent && self.chooses_nothing() && self.profile_over(config).is_none() {
            config.add_agent_hints();
        }
        Ok(())
    }

    /// The choice in words, as a record names what made it: such as `--profile ci --tier
    /// strict`, or `profile agent of [hook]`; empty when it changes nothing.
    fn words(&self, config: &Config) -> String {
        let mut words = Vec::new();
        match self.profile_over(config) {
            Some((profile, None)) => words.push(format!("--profile {profile}")),
            Some((profile, Some(_))) => words.push(format!("profile {profile} of [hook]")),
            None => {}
        }
        if let Some(tier) = self.tier {
            words.push(format!("--tier {}", tier.as_str()));
        }
        words.extend(self.uses.iter().map(|items| format!("--use {items}")));
        if self.adds_hints(config) {
            words.push("security hints of agent checks".to_owned());
        }
        words.join(" ")
    }

    /// What the choice adds to the digest of the configuration: nothing without one, so
    /// reports keep their digest. `config` is `tx0.toml` as read, for the profile of
    /// `[hook]`.
    fn digest_text(&self, config: &Config) -> String {
        let mut out = String::new();
        match (&self.profile, config.hook_profile) {
            (Some(profile), _) => {
                let _ = write!(out, " profile={profile}");
            }
            (None, Some((name, _))) if self.hook => {
                let _ = write!(out, " hook-profile={name}");
            }
            _ => {}
        }
        for items in &self.uses {
            let _ = write!(out, " use={items}");
        }
        if self.adds_hints(config) {
            out.push_str(" agent-hints");
        }
        out
    }

    /// Whether this choice adds the security hints to `config`, `tx0.toml` as read.
    fn adds_hints(&self, config: &Config) -> bool {
        self.agent
            && self.chooses_nothing()
            && self.profile_over(config).is_none()
            && config.agent_hints_apply()
    }
}

/// A tree with its configuration and the cache.
pub(crate) struct Tree<'a> {
    pub(crate) root: PathBuf,
    pub(crate) config: Config,
    pub(crate) checker: &'a Checker,
    pub(crate) context: &'a Context,
    /// `b3:` and a fingerprint of `tx0.toml` and the tier in force: reports made with
    /// different digests may come from different rules and settings.
    pub(crate) config_digest: String,
    /// What chose the configuration over `tx0.toml`, in words, such as `--profile ci`;
    /// empty for the project configuration.
    pub(crate) selection: String,
    /// Opened when first needed: a check whose answer is known needs no cache.
    cache: OnceLock<Option<Cache>>,
    /// Where checks count the files they are done with, for a line of progress.
    pub(crate) progress: Option<Arc<Progress>>,
    /// Directories the last refresh could not list, with why: the checks that follow report
    /// them with the files that could not be read.
    unlisted: Mutex<Vec<(String, String)>>,
}

impl<'a> Tree<'a> {
    /// The configuration its checks run with, as the record of the last check names it.
    pub(crate) fn source(&self) -> crate::last::Source {
        crate::last::Source::new(&self.config_digest, &self.selection)
    }

    /// Whether its checks run a rule on a path, for the record of the last check.
    pub(crate) fn runs(&self) -> impl Fn(&str, &str) -> bool + Sync + '_ {
        let catalog = self.checker.catalog();
        move |path, rule| resolve_rule(catalog, &self.config, path, rule).is_some_and(|e| e.enabled())
    }

    /// Reads `tx0.toml` of `root`, changed as `choice` says.
    pub(crate) fn open(
        root: &Path,
        checker: &'a Checker,
        context: &'a Context,
        choice: &Choice,
    ) -> Result<Self, Error> {
        let mut tree = Self::open_in_memory(root, checker, context, choice)?;
        // Opened when first needed.
        tree.cache = OnceLock::new();
        // The checks of a command count where its progress is shown.
        tree.progress = crate::progress::current();
        Ok(tree)
    }

    /// Like [`Tree::open`], without the cache on disk: for the configuration alone, and for
    /// servers whose checker already holds the analyses they need in memory.
    pub(crate) fn open_in_memory(
        root: &Path,
        checker: &'a Checker,
        context: &'a Context,
        choice: &Choice,
    ) -> Result<Self, Error> {
        let (mut config, text) = read_config(root, checker)?;
        let choice_text = choice.digest_text(&config);
        let selection = choice.words(&config);
        choice.apply(&mut config)?;
        let digest = Fingerprint::of_bytes(
            "tx0 config digest v1",
            format!("{}{choice_text}\n{text}", config.tier.as_str()).as_bytes(),
        );
        let cache = OnceLock::new();
        let _ = cache.set(None);
        Ok(Self {
            root: root.to_owned(),
            config,
            checker,
            context,
            config_digest: format!("b3:{}", digest.to_hex()),
            selection,
            cache,
            progress: None,
            unlisted: Mutex::new(Vec::new()),
        })
    }

    /// The cache, when this process can use it.
    pub(crate) fn cache(&self) -> Option<&Cache> {
        self.cache.get_or_init(|| timed(self.context, "open cache", || open_cache(self.context))).as_ref()
    }

    /// A request to check `files`; `partial` when they are only some files of the tree.
    pub(crate) fn request<'r>(&'r self, files: &'r [tx0_index::Entry], partial: bool) -> Request<'r> {
        Request {
            root: &self.root,
            files,
            config: &self.config,
            cache: self.cache(),
            today: self.context.today,
            threads: tx0_parallel::threads().min(files.len()).max(1),
            build: crate::BUILD,
            measures: self.config.duplicates.reported(),
            partial,
        }
    }

    /// Refreshes the index and checks the files within `scope` (all for an empty scope).
    pub(crate) fn check(&self, scope: &[String]) -> Result<Checked, Error> {
        let files = self.files(scope)?;
        self.check_files(files.entries(), files.all(), scope)
    }

    /// Checks the files of an index that are within `scope` (all for an empty scope);
    /// `narrow` when the index holds only some files of the tree, such as the changed ones.
    pub(crate) fn check_index(
        &self,
        index: &tx0_index::Index,
        scope: &[String],
        narrow: bool,
    ) -> Result<Checked, Error> {
        let scoped: Vec<tx0_index::Entry>;
        let files = if scope.is_empty() {
            index.entries()
        } else {
            scoped = index.entries().iter().filter(|e| within(scope, &e.path)).cloned().collect();
            &scoped
        };
        self.check_files_of(files, index.entries(), scope, narrow || !scope.is_empty())
    }

    /// The files within `scope` (all for an empty scope), from the refreshed index.
    ///
    /// A scope of files, as a hook or an editor gives, looks only at those files: the tree is
    /// not walked and the index is neither read nor written. Otherwise, in a process that
    /// answers for a daemon, the daemon's index is current and nothing is looked at.
    pub(crate) fn files(&self, scope: &[String]) -> Result<Files, Error> {
        // A few named files are looked at directly, even with a daemon: filtering its index
        // of the whole tree for them costs more.
        if let Some(entries) = timed(self.context, "look at files", || self.files_alone(scope))? {
            return Ok(Files { warm: None, index: None, scoped: Some(entries) });
        }
        if let Some(warm) = crate::daemon::warm(&self.root) {
            // A daemon keeps the index current: nothing needs to be looked at.
            let scoped = (!scope.is_empty()).then(|| {
                let mut sorted = scope.to_vec();
                sorted.sort();
                warm.index.entries().iter().filter(|e| within_sorted(&sorted, &e.path)).cloned().collect()
            });
            return Ok(Files { warm: Some(warm), index: None, scoped });
        }
        // The check reads the files it analyzes, so it hashes those the index has not; the
        // search for duplicated code keys its cache by content before reading, so it needs
        // every file hashed first.
        let options = tx0_index::Options {
            hash_later: !self.config.duplicates.reported(),
            ..crate::check::index_options()
        };
        let (index, changes) = crate::refreshed_with(&self.root, self.context, options)?;
        *self.unlisted.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = changes.unreadable;
        let scoped = (!scope.is_empty()).then(|| {
            let mut sorted = scope.to_vec();
            sorted.sort();
            index.entries().iter().filter(|e| within_sorted(&sorted, &e.path)).cloned().collect()
        });
        Ok(Files { warm: None, index: Some(index), scoped })
    }

    /// Records in the saved index the contents the check hashed for entries the refresh left
    /// unhashed, so that the next refresh trusts them.
    /// Files the check did not read, such as those no rule runs on, are hashed here, so that
    /// every entry the next refresh trusts holds a content fingerprint. Gives the contents of
    /// every entry of `files` that was left unhashed.
    fn record_contents(
        &self,
        files: &[tx0_index::Entry],
        contents: &BTreeMap<String, tx0_fingerprint::Fingerprint>,
    ) -> BTreeMap<String, tx0_fingerprint::Fingerprint> {
        let hashed: BTreeMap<String, tx0_fingerprint::Fingerprint> = files
            .iter()
            .filter(|e| unhashed(e))
            .filter_map(|e| {
                let content = match contents.get(&e.path) {
                    Some(content) => *content,
                    None => tx0_index::fingerprint_file(&self.root.join(&e.path)).ok()?,
                };
                Some((e.path.clone(), content))
            })
            .collect();
        let state = State::for_root(&self.root, self.context);
        let mut index = state.load();
        let mut recorded = false;
        for (path, content) in &hashed {
            recorded |= index.record_content(path, *content);
        }
        if recorded && let Err(error) = state.save(&index) {
            eprintln!("tx0: warning: the index was not saved: {error}");
        }
        hashed
    }

    /// The entries of a scope that names only files, made without the index; `None` for
    /// the whole tree or a scope with directories.
    fn files_alone(&self, scope: &[String]) -> Result<Option<Vec<tx0_index::Entry>>, Error> {
        if scope.is_empty()
            || self.config.duplicates.reported()
            || scope.iter().any(|path| self.root.join(path).is_dir())
        {
            return Ok(None);
        }
        let mut tree = index_scope(&self.root);
        tx0_index::Index::entries_of(&mut tree, scope).map(Some).map_err(|e| Error::Io(self.root.clone(), e))
    }

    /// Turns on, as a line of `[rules]` would, the rule of each finding of `ids` that the
    /// last-run record holds when that rule does not run in this configuration: the ids
    /// came from a check with another profile, tier or `--use`, and `explain`, `fix` and
    /// `suppress` act on those findings all the same.
    pub(crate) fn with_recorded_rules(mut self, ids: &[&str]) -> Self {
        if ids.is_empty() {
            return self;
        }
        let state = State::for_root(&self.root, self.context);
        // Every finding an ambiguous id matches, so that the check lists them all.
        let found = ids.iter().filter_map(|id| crate::last::candidates(&state.last, id)).flatten();
        for found in found {
            let catalog = self.checker.catalog();
            let Some(info) = catalog.rule(&found.rule) else { continue };
            let runs =
                resolve_rule(catalog, &self.config, &found.path, &found.rule).is_some_and(|e| e.enabled());
            if !runs && !self.config.excludes(&found.path) {
                let setting = tx0_config::Setting { level: Some(info.level), params: BTreeMap::new() };
                let at = tx0_toml::Position { line: 0, column: 0 };
                self.config.rules.push(tx0_config::RuleSetting { pattern: found.rule, setting, at });
            }
        }
        self
    }

    /// Checks what is needed to find the findings that `ids` name: through the last-run
    /// record only the files they are in, else the files within `scope` (all for an empty
    /// scope). The ids of the named findings are those the record gives.
    pub(crate) fn check_ids(&self, ids: &[&str], scope: &[String]) -> Result<Checked, Error> {
        if ids.is_empty() {
            return self.check(scope);
        }
        if let Some(checked) = timed(self.context, "find ids", || self.check_recorded(ids, scope))? {
            return Ok(checked);
        }
        self.check(scope)
    }

    /// The check of the files the record says the findings of `ids` are in, if each id names
    /// one recorded finding within `scope` that is still there.
    fn check_recorded(&self, ids: &[&str], scope: &[String]) -> Result<Option<Checked>, Error> {
        if ids.is_empty() {
            return Ok(None);
        }
        let state = State::for_root(&self.root, self.context);
        let Some(found) = ids.iter().map(|id| crate::last::find(&state.last, id)).collect::<Option<Vec<_>>>()
        else {
            return Ok(None);
        };
        if !found.iter().all(|f| within(scope, &f.path)) {
            return Ok(None);
        }
        let mut paths: Vec<String> = found.iter().map(|f| f.path.clone()).collect();
        paths.sort();
        paths.dedup();
        let mut checked = self.check(&paths)?;
        let mut positions = Vec::with_capacity(found.len());
        for f in &found {
            let identity = Fingerprint::from_hex(&f.identity);
            let Some(i) = checked
                .all
                .iter()
                .position(|finding| finding.path == f.path && Some(finding.identity) == identity)
            else {
                return Ok(None);
            };
            checked.ids[i].clone_from(&f.id);
            positions.push(i);
        }
        // Another finding of these files could match an id too; the whole check decides then.
        let unique = ids.iter().zip(&positions).all(|(id, &i)| checked.find(id).is_ok_and(|at| at == i));
        Ok(unique.then_some(checked))
    }

    /// Checks `files`, the files within `scope`; `all` are the files of the tree as far as
    /// they are known, which the search for duplicated code needs.
    pub(crate) fn check_files(
        &self,
        files: &[tx0_index::Entry],
        all: &[tx0_index::Entry],
        scope: &[String],
    ) -> Result<Checked, Error> {
        self.check_files_of(files, all, scope, !scope.is_empty())
    }

    /// [`Tree::check_files`], `partial` when `files` are only some files of the tree.
    fn check_files_of(
        &self,
        files: &[tx0_index::Entry],
        all: &[tx0_index::Entry],
        scope: &[String],
        partial: bool,
    ) -> Result<Checked, Error> {
        let entries = all;
        let progress = self.progress.as_deref();
        let mut report =
            timed(self.context, "check", || self.checker.check_with(&self.request(files, partial), progress))
                .map_err(|e| Error::Io(self.root.clone(), e))?;
        if let Some(progress) = progress.filter(|_| self.config.duplicates.reported()) {
            progress.set_phase(tx0_check::Phase::Duplicates);
        }
        let hashed = if files.iter().any(unhashed) {
            timed(self.context, "record contents", || self.record_contents(files, &report.contents))
        } else {
            BTreeMap::new()
        };
        report.findings.extend(crate::quality::duplicate_findings(self, all, scope)?);
        // Directories that could not be listed, where they concern the scope.
        let unlisted =
            std::mem::take(&mut *self.unlisted.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        report.skipped.extend(
            unlisted
                .into_iter()
                .filter(|(dir, _)| {
                    scope.is_empty()
                        || scope
                            .iter()
                            .any(|s| s.starts_with(dir.as_str()) || dir.starts_with(&format!("{s}/")))
                })
                .map(|(path, reason)| tx0_check::Skipped {
                    path,
                    reason: tx0_check::Skip::Unreadable(reason),
                }),
        );
        report.skipped.sort();
        if let Some(progress) = progress {
            progress.set_phase(tx0_check::Phase::Report);
        }
        if self.context.timings {
            for note in &report.notes {
                eprintln!("{note}");
            }
            eprintln!(
                "most work in the analysis of one file: {} of {} steps",
                tx0_check::most_steps(),
                tx0_budget::FILE_STEPS
            );
            eprintln!(
                "most memory held by the analysis of one file: {} of {} MiB",
                tx0_check::most_held() >> 20,
                tx0_budget::FILE_MEMORY >> 20
            );
        }
        if self.context.timings && (report.second_phase.files > 0 || report.second_phase.reused > 0) {
            let s = report.second_phase;
            eprintln!(
                "second phase: {} files, {} types, {} KiB; summaries {} extracted, {} cached, {} parsed again; \
                 {} files checked, {} reused; {:.1} ms summaries, {:.1} ms views, {:.1} ms outcomes, \
                 {:.1} ms findings",
                s.files,
                s.types,
                s.bytes / 1024,
                s.extracted,
                s.cached,
                s.reparsed,
                s.rechecked,
                s.reused,
                s.summaries_time.as_secs_f64() * 1e3,
                s.views_time.as_secs_f64() * 1e3,
                s.outcomes_time.as_secs_f64() * 1e3,
                s.findings_time.as_secs_f64() * 1e3,
            );
            eprintln!(
                "second phase work: {} of {} steps, {} views past their budget",
                s.work, s.limit, s.past_budget
            );
        }
        timed(self.context, "sync cache", || self.sync());
        let all = timed(self.context, "merge findings", || {
            merged(std::mem::take(&mut report.findings), std::mem::take(&mut report.problems))
        });
        // The files a check of the whole tree saw, for telling later whether its findings are
        // still current.
        let tree = scope.is_empty().then(|| {
            timed(self.context, "tree root", || {
                let files: Vec<(&str, Fingerprint)> =
                    entries.iter().map(|e| (e.path.as_str(), e.content)).collect();
                tx0_index::Tree::root_of_sorted(&files)
            })
        });
        let mut checked = self.checked(report, all, scope.to_vec());
        checked.tree = tree.map(|root| (root, entries.len()));
        checked.hashed = hashed;
        if !scope.is_empty() {
            let state = State::for_root(&self.root, self.context);
            timed(self.context, "recorded copies", || checked.regard_copies(&state.last));
        }
        Ok(checked)
    }

    /// What a check produced, with ids and the positions its findings use. `all` holds the
    /// findings and problems of `report`, sorted.
    fn checked(&self, mut report: Report, all: Vec<Finding>, scope: Vec<String>) -> Checked {
        let ids = timed(self.context, "finding ids", || ids_of(&all));
        let known = std::mem::take(&mut report.positions);
        let (positions, changed) = timed(self.context, "find positions", || {
            find_positions(&self.root, &all, &report.contents, known)
        });
        let secrets = secret_spans(&all);
        Checked {
            report,
            all,
            ids,
            root: self.root.clone(),
            positions,
            secrets,
            changed,
            scope,
            since: None,
            tree: None,
            hashed: BTreeMap::new(),
            copies: Vec::new(),
        }
    }

    /// Checks `text` as the content of `path`, through the cache.
    pub(crate) fn check_text(&self, path: &str, text: &str) -> Option<FileReport> {
        self.checker.check_text(&self.request(&[], true), path, text)
    }

    /// Checks each text as the content of its path, through the cache, with the second
    /// phase over them together: the findings to compare with a check of those files.
    pub(crate) fn check_texts(&self, texts: &[(&str, &str)]) -> Vec<Option<FileReport>> {
        self.checker.check_texts(&self.request(&[], true), texts)
    }

    /// Checks `text` as the content of `path` as a check of that one file would, with the
    /// second phase, so that findings that follow values across its functions are there.
    pub(crate) fn check_text_whole(&self, path: &str, text: &str) -> Option<FileReport> {
        self.check_texts(&[(path, text)]).pop().flatten()
    }

    /// Writes what was added to the cache.
    pub(crate) fn sync(&self) {
        if let Some(Some(cache)) = self.cache.get() {
            cache.offer_sync();
        }
    }
}

/// Findings whose id hashes one thread works out at a time in [`ids_of`].
const ID_CHUNK: usize = 16_384;

/// The ids of `findings`, as [`finding_ids`] gives them, with the hash of every identity
/// taken on all cores: one hash per finding is most of the work in a tree with many.
fn ids_of(findings: &[Finding]) -> Vec<String> {
    if findings.len() <= ID_CHUNK {
        return finding_ids(findings);
    }
    let chunks: Vec<&[Finding]> = findings.chunks(ID_CHUNK).collect();
    let parts = tx0_parallel::try_map(&chunks, tx0_parallel::threads(), |chunk| {
        Ok::<_, std::convert::Infallible>(
            chunk.iter().map(|f| tx0_diagnostics::id_hash(f.identity)).collect::<Vec<_>>(),
        )
    });
    let hashes = match parts {
        Ok(parts) => parts.concat(),
        Err(never) => match never {},
    };
    let paths: Vec<&str> = findings.iter().map(|f| f.path.as_str()).collect();
    tx0_diagnostics::ids_of_hashes(&hashes, &paths)
}

/// The findings and the problems of a check together, in the order every output uses.
pub(crate) fn merged(mut findings: Vec<Finding>, problems: Vec<Finding>) -> Vec<Finding> {
    findings.extend(problems);
    tx0_diagnostics::sort_findings(&mut findings);
    findings
}

/// Positions of the offsets that findings use, by path, each table sorted by offset.
type PositionTables = HashMap<String, Vec<(u32, Position)>>;

/// Threads that read files to find positions.
const POSITION_THREADS: usize = 4;

/// The positions of the offsets the findings use, by file: from the positions the analyses
/// recorded (`known`), and where those do not cover a file's findings, as for findings of
/// the second phase, by reading the file. Files are read on all cores, once, and of each only
/// the positions of the offsets its findings use are kept. Outputs that need lines and
/// columns but no excerpts then need no texts, and none is held longer than it takes to find
/// them.
fn find_positions(
    root: &Path,
    findings: &[Finding],
    contents: &BTreeMap<String, tx0_fingerprint::Fingerprint>,
    mut known: HashMap<String, Vec<(u32, Position)>>,
) -> (PositionTables, BTreeSet<String>) {
    // Findings are sorted by path: one group per file.
    let mut groups: Vec<(&str, Vec<u32>)> = Vec::new();
    for finding in findings {
        if groups.last().is_none_or(|(path, _)| *path != finding.path) {
            groups.push((&finding.path, Vec::new()));
        }
        groups.last_mut().expect("pushed above").1.extend(tx0_diagnostics::offsets_of(finding));
    }
    let mut tables = PositionTables::new();
    groups.retain(|(path, offsets)| {
        let Some(table) = known.remove(*path) else { return true };
        let covered = offsets.iter().all(|o| table.binary_search_by_key(o, |(offset, _)| *offset).is_ok());
        if covered {
            tables.insert((*path).to_owned(), table);
        }
        !covered
    });
    drop(known);
    // Each thread holds one file at a time, in a buffer it reuses; a few threads keep up with
    // the disk, and the largest files of a tree stay out of memory but for a few at once.
    let threads = tx0_parallel::threads().min(POSITION_THREADS);
    let threads = threads.min(groups.len().div_ceil(64)).max(1);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || {
        let mut found = Vec::new();
        let mut buffer = Vec::new();
        while let Some((path, offsets)) = groups.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
        {
            buffer.clear();
            let read = fs::File::open(root.join(path))
                .and_then(|mut file| std::io::Read::read_to_end(&mut file, &mut buffer));
            if read.is_err() {
                continue;
            }
            if contents.get(*path) != Some(&tx0_check::content_fingerprint(&buffer)) {
                found.push(((*path).to_owned(), None));
                continue;
            }
            let Ok(text) = std::str::from_utf8(&buffer) else { continue };
            found.push(((*path).to_owned(), Some(tx0_diagnostics::positions_of(text, offsets))));
            if buffer.capacity() > 16 << 20 {
                buffer = Vec::new();
            }
        }
        found
    };
    // A few files, as after a hook, are read on this thread: starting one costs more.
    let found: Vec<_> = if threads == 1 {
        work()
    } else {
        thread::scope(|scope| {
            let workers: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
            workers.into_iter().flat_map(|w| w.join().expect("reading threads do not panic")).collect()
        })
    };
    let mut changed = BTreeSet::new();
    for (path, table) in found {
        match table {
            Some(table) => {
                tables.insert(path, table);
            }
            None => {
                changed.insert(path);
            }
        }
    }
    (tables, changed)
}

/// The texts of the files of a tree, read when asked for. Outputs ask for one file at a time,
/// so a check with findings in every file does not hold every file. Positions come from the
/// tables made after the check.
///
/// Outputs show the code findings point at, so the secrets that findings point at are
/// masked in the texts given out here.
#[derive(Debug)]
pub(crate) struct FileTexts<'a> {
    root: &'a Path,
    positions: &'a PositionTables,
    contents: &'a BTreeMap<String, tx0_fingerprint::Fingerprint>,
    secrets: &'a SecretSpans,
}

impl tx0_diagnostics::SourceTexts for FileTexts<'_> {
    fn text(&self, path: &str) -> Option<std::borrow::Cow<'_, str>> {
        let text = read_unchanged(self.root, path, self.contents)?;
        let masked = self
            .secrets
            .get(path)
            .and_then(|spans| tx0_diagnostics::mask_spans(&text, spans.iter().copied()));
        Some(std::borrow::Cow::Owned(masked.unwrap_or(text)))
    }

    fn positions(&self, path: &str) -> Option<Positions<'_>> {
        self.positions.get(path).map(|table| Positions::Table(table))
    }
}

/// The spans of the findings that point at secrets, by path.
pub(crate) type SecretSpans = BTreeMap<String, Vec<tx0_diagnostics::Span>>;

/// The spans of the findings of `findings` that point at secrets, by path.
pub(crate) fn secret_spans(findings: &[Finding]) -> SecretSpans {
    let mut spans = SecretSpans::new();
    for finding in findings.iter().filter(|f| tx0_diagnostics::covers_secret(&f.rule)) {
        spans.entry(finding.path.clone()).or_default().push(finding.span);
    }
    spans
}

/// The text of the file at `path` below `root`, if it is still the one with the fingerprint
/// the check recorded in `contents`.
fn read_unchanged(
    root: &Path,
    path: &str,
    contents: &BTreeMap<String, tx0_fingerprint::Fingerprint>,
) -> Option<String> {
    let bytes = fs::read(root.join(path)).ok()?;
    if contents.get(path) != Some(&tx0_check::content_fingerprint(&bytes)) {
        return None;
    }
    String::from_utf8(bytes).ok()
}

/// The files a check looks at.
pub(crate) struct Files {
    warm: Option<std::sync::Arc<crate::daemon::Warm>>,
    index: Option<tx0_index::Index>,
    /// The entries within the scope, when there is one.
    scoped: Option<Vec<tx0_index::Entry>>,
}

impl Files {
    /// Every file of the tree that is known: all with an index or a daemon, else only the
    /// named files.
    pub(crate) fn all(&self) -> &[tx0_index::Entry] {
        match (&self.index, &self.warm) {
            (Some(index), _) => index.entries(),
            (None, Some(warm)) => warm.index.entries(),
            (None, None) => self.entries(),
        }
    }

    pub(crate) fn entries(&self) -> &[tx0_index::Entry] {
        match (&self.scoped, &self.index, &self.warm) {
            (Some(scoped), _, _) => scoped,
            (None, Some(index), _) => index.entries(),
            (None, None, Some(warm)) => warm.index.entries(),
            (None, None, None) => &[],
        }
    }
}

/// Everything a check of a tree produced. The texts of files are read again when an output
/// needs them, rather than held.
pub(crate) struct Checked {
    /// The counts and file lists of the check; its findings and problems are in `all`.
    pub(crate) report: Report,
    /// Findings and problems with suppressions, sorted.
    pub(crate) all: Vec<Finding>,
    /// The id of each finding of `all`.
    pub(crate) ids: Vec<String>,
    root: PathBuf,
    positions: PositionTables,
    /// The secrets findings point at, which outputs mask.
    secrets: SecretSpans,
    /// Files with findings that changed after they were checked: their spans would point to
    /// the wrong places, so their texts are not used.
    pub(crate) changed: BTreeSet<String>,
    /// What was checked; empty for the whole tree.
    pub(crate) scope: Vec<String>,
    /// With `--since` or `--changed`, the changed files, which alone were checked, and what
    /// they were at the revision.
    pub(crate) since: Option<Base>,
    /// The root fingerprint and file count of the index that was checked, when the check
    /// covered the whole of it.
    pub(crate) tree: Option<(Fingerprint, usize)>,
    /// The contents of the files the index left unhashed, as the check recorded them in the
    /// index (see `tx0_index::Options::hash_later`).
    pub(crate) hashed: BTreeMap<String, tx0_fingerprint::Fingerprint>,
    /// For a check of part of the tree: the recorded copies of its findings in files it did
    /// not look at, with their ids. The ids of `all` are those of a report with them, and an
    /// id that names one of them names nothing here.
    pub(crate) copies: Vec<(crate::last::Copy, String)>,
}

impl Checked {
    pub(crate) fn sources(&self) -> FileTexts<'_> {
        FileTexts {
            root: &self.root,
            positions: &self.positions,
            contents: &self.report.contents,
            secrets: &self.secrets,
        }
    }

    /// The text of a file of the tree, read now; empty if it cannot be read or is no longer
    /// the text the findings were made from.
    pub(crate) fn text(&self, path: &str) -> String {
        self.unchanged_text(path).unwrap_or_default()
    }

    /// The text of a file of the tree, read now, if it is still the one the findings were
    /// made from.
    pub(crate) fn unchanged_text(&self, path: &str) -> Option<String> {
        read_unchanged(&self.root, path, &self.report.contents)
    }

    /// Whether a path was part of this check.
    pub(crate) fn contains_path(&self, path: &str) -> bool {
        within(&self.scope, path) && self.since.as_ref().is_none_or(|base| base.changed().contains(path))
    }

    /// Whether only part of the tree was checked.
    pub(crate) fn is_partial(&self) -> bool {
        !self.scope.is_empty() || self.since.is_some()
    }

    /// What a partial check covered, as paths and directories: the scope, or with `--since`
    /// the changed files within it.
    pub(crate) fn covered(&self) -> Vec<String> {
        match &self.since {
            Some(base) => base.changed().iter().filter(|p| within(&self.scope, p)).cloned().collect(),
            None => self.scope.clone(),
        }
    }

    /// For a check of part of the tree, takes in the copies of its findings that the record
    /// at `record` holds in files the check did not look at (see [`Checked::copies`]), and
    /// gives the findings the ids a check with those files gives them: a finding that has a
    /// copy elsewhere is shown with its longer id, which names it alone.
    pub(crate) fn regard_copies(&mut self, record: &Path) {
        self.copies.clear();
        if !self.is_partial() || self.all.is_empty() {
            return;
        }
        // A copy in a file that is gone since it was recorded is no copy.
        let copies: Vec<crate::last::Copy> =
            crate::last::copies_outside(record, &self.all, |path| self.contains_path(path))
                .into_iter()
                .filter(|copy| self.root.join(&copy.path).is_file())
                .collect();
        if copies.is_empty() {
            self.ids = ids_of(&self.all);
            return;
        }
        let mut hashes: Vec<Fingerprint> =
            self.all.iter().map(|f| tx0_diagnostics::id_hash(f.identity)).collect();
        let mut paths: Vec<&str> = self.all.iter().map(|f| f.path.as_str()).collect();
        hashes.extend(copies.iter().map(|c| tx0_diagnostics::id_hash(c.identity)));
        paths.extend(copies.iter().map(|c| c.path.as_str()));
        let mut ids = tx0_diagnostics::ids_of_hashes(&hashes, &paths);
        let theirs = ids.split_off(self.all.len());
        self.ids = ids;
        self.copies = copies.into_iter().zip(theirs).collect();
    }

    /// The finding with an id given on the command line or in a tool call. The copies of a
    /// partial check count: an id that names one of them, or a finding and one of them, names
    /// no finding of the check.
    pub(crate) fn find(&self, id: &str) -> Result<usize, Error> {
        let n = self.all.len();
        let ids: Vec<String> =
            self.ids.iter().cloned().chain(self.copies.iter().map(|(_, id)| id.clone())).collect();
        let finding = |i: usize| match i.checked_sub(n) {
            None => (self.all[i].identity, self.all[i].path.as_str()),
            Some(k) => (self.copies[k].0.identity, self.copies[k].0.path.as_str()),
        };
        let describe = |i: usize| match i.checked_sub(n) {
            None => format!("{} ({} in {})", ids[i], self.all[i].rule, self.all[i].path),
            Some(k) => format!("{} ({} in {})", ids[i], self.copies[k].0.rule, self.copies[k].0.path),
        };
        match tx0_diagnostics::resolve_id_in(id, &ids, finding) {
            Ok(i) if i < n => Ok(i),
            Ok(i) => Err(Error::Invalid(format!(
                "`{}` names a finding in {}, which this check did not look at",
                id.trim(),
                self.copies[i - n].0.path
            ))),
            Err(IdError::Ambiguous(input, several)) => {
                let candidates: Vec<String> =
                    several.iter().filter_map(|id| ids.iter().position(|i| i == id)).map(describe).collect();
                Err(Error::Invalid(format!(
                    "`{input}` matches several findings: {}; give the id of the one you mean",
                    candidates.join(", ")
                )))
            }
            Err(e) => Err(Error::Invalid(e.to_string())),
        }
    }
}

/// Whether the index left an entry for the check to hash (see `tx0_index::Options::hash_later`).
fn unhashed(entry: &tx0_index::Entry) -> bool {
    entry.content == tx0_index::metadata_fingerprint(&entry.path, &entry.stat)
}

/// The entries with the contents the check hashed in place of those the index left
/// unhashed, or `None` if there were none.
fn with_contents(
    entries: &[tx0_index::Entry],
    contents: &BTreeMap<String, tx0_fingerprint::Fingerprint>,
) -> Option<Vec<tx0_index::Entry>> {
    entries.iter().any(unhashed).then(|| {
        entries
            .iter()
            .map(|entry| match contents.get(&entry.path) {
                Some(content) if unhashed(entry) => tx0_index::Entry { content: *content, ..entry.clone() },
                _ => entry.clone(),
            })
            .collect()
    })
}

/// Checks the tree of `target` and reports in the format of `options`.
#[allow(
    clippy::too_many_lines,
    reason = "one check from the kept report to the gate, with the record written beside the rendering"
)]
pub(crate) fn run(
    target: &Target,
    options: &Options,
    push: Option<&crate::remote::PushOptions>,
    context: &Context,
    out: &mut dyn Write,
) -> Result<(), Error> {
    let start = Instant::now();
    let human = options.format == Format::Human;
    let console = &context.console;
    let rules = checker();
    let tree = Tree::open(&target.root, &rules, context, &options.choice)?;
    let state = State::for_root(&tree.root, context);
    // A report drawn for a terminal depends on its size and colors: it is not kept.
    let rich = human && console.rich();
    // `--no-cache` asks for every file to be analysed again, so no report is taken either.
    let reused = options.since.is_none() && !options.delta && !rich && !context.no_cache && push.is_none();
    let files = if reused { Some(tree.files(&target.scope)?) } else { None };
    let key = files.as_ref().and_then(|files| {
        // Duplicated code within the scope depends on every file of the tree.
        let keyed = if tree.config.duplicates.reported() { files.all() } else { files.entries() };
        timed(context, "report key", || reuse::key(&tree, keyed, &target.scope, options))
    });
    if let Some(stored) = key.and_then(|key| timed(context, "load report", || reuse::load(&state, key))) {
        reuse::drop_parts(&state);
        for note in &stored.notes {
            eprintln!("tx0: {note}");
        }
        out.write_all(&stored.output).map_err(Error::output)?;
        return stored.failed.map_or(Ok(()), |failed| Err(Error::Gate(failed)));
    }
    let checked = match &files {
        Some(files) => tree.check_files(files.entries(), files.all(), &target.scope)?,
        None => report::check(&tree, &target.scope, options)?,
    };
    // The report is kept under the key of the contents the check hashed, which is the key
    // the next run computes from the index.
    let key = match (&files, key) {
        (Some(files), Some(_)) => {
            let keyed = if tree.config.duplicates.reported() { files.all() } else { files.entries() };
            match with_contents(keyed, &checked.hashed) {
                Some(hashed) => reuse::key(&tree, &hashed, &target.scope, options),
                None => key,
            }
        }
        (_, key) => key,
    };
    // A report with files that could not be read is not kept: whether they can be read the
    // next time is not in its key. Files skipped for their content are, and their notes are
    // kept with the report, the human format's on standard error beside it.
    // A report of more findings than the last-run record holds is not kept either: keeping
    // it would hold all of it in memory while it is written, as much again as the findings.
    let key = key.filter(|_| {
        checked.report.skipped.iter().all(|s| s.reason.follows_from_content())
            && checked.all.len() <= crate::last::RECORD_FINDINGS
    });
    let notes: Vec<String> = if human { report::skip_notes(&checked) } else { Vec::new() };
    drop(files);
    // Without `--delta` the report does not depend on the last-run record, so the record is
    // written on another thread while the report is rendered and packed. A kept report is
    // written after the record, whose header it names.
    let source = tree.source();
    let digest = &source;
    let last = &state.last;
    let runs = tree.runs();
    let checked = &checked;
    let outcome = timed(context, "select", || {
        if options.delta {
            report::select(&tree, checked, options)
        } else {
            report::choose(&tree, checked, options, None)
        }
    });
    let outcome = match outcome {
        Ok(outcome) => outcome,
        Err(error) => {
            if !options.delta && !context.no_cache {
                crate::last::save(last, checked, digest, None, &runs);
            }
            return Err(error);
        }
    };
    // A JSON report of every finding of the whole tree is, line for line, the body of the
    // record: it is written once and serves both.
    let all_lines = options.format == Format::Json
        && !options.delta
        && !checked.is_partial()
        && outcome.status.is_none()
        && outcome.gone.is_empty()
        && outcome.shown.len() == checked.all.len();
    // Notes about skipped files end the report but are no lines of the record.
    let note_lines = if all_lines {
        report::skipped_lines(&checked.report.skipped) + &report::templated_lines(&checked.report.templated)
    } else {
        String::new()
    };
    let note_lines = note_lines.as_str();
    // Without a record to write, the lines are written batch by batch as they are formatted
    // instead, so that millions of findings are not held twice.
    let json_body = (all_lines && !context.no_cache && checked.all.len() <= crate::last::RECORD_FINDINGS)
        .then(|| timed(context, "render lines", || crate::last::json_pieces(checked)));
    let json_body = json_body.as_deref();
    let outcome = thread::scope(|scope| -> Result<report::Outcome, Error> {
        let recording = (!options.delta && !context.no_cache).then(|| {
            scope.spawn(move || {
                let started = Instant::now();
                crate::last::save(last, checked, digest, json_body, &runs);
                started.elapsed()
            })
        });
        let recorded = || {
            if let Some(took) = recording.map(|r| r.join().expect("recording does not panic"))
                && context.timings
            {
                eprintln!("save last run: {:.1} ms, beside the rendering", took.as_secs_f64() * 1e3);
            }
        };
        if let (Some(key), Some(body)) = (key, json_body) {
            // The lines are written out and packed where they are.
            let mut stream = report::Stream { inner: out, error: None };
            let written = timed(context, "write", || {
                body.iter().try_for_each(|piece| stream.write_str(piece))?;
                stream.write_str(note_lines)
            });
            if written.is_err() {
                recorded();
                let error = stream.error.unwrap_or_else(|| std::io::Error::other("formatting failed"));
                return Err(Error::output(error));
            }
            let limit = reuse::limit(store_config(context).budget);
            let packed = timed(context, "pack report", || reuse::pack_pieces(body, note_lines, limit));
            recorded();
            if let Some(packed) = packed {
                let failed =
                    (!outcome.summary.passed()).then(|| outcome.summary.gate.clone().unwrap_or_default());
                timed(context, "save report", || {
                    reuse::save_packed(&state, key, &packed, failed.as_deref(), &notes);
                });
            }
        } else if let Some(key) = key {
            // Written as it is formatted, and kept for the next run unless it is too large to
            // keep, so a large report is neither held in full nor copied.
            let mut stream = report::Stream { inner: out, error: None };
            let limit = reuse::limit(store_config(context).budget);
            // Sized for the lines of the findings, so that a large report is not copied again
            // each time it outgrows its buffer; never beyond what would be kept.
            let guess = checked.all.len().saturating_mul(tx0_diagnostics::JSON_LINE_GUESS).min(limit);
            let mut keeping =
                report::Keeping { out: &mut stream, kept: Some(String::with_capacity(guess)), limit };
            let written = timed(context, "render", || {
                report::render_to(&mut keeping, &tree, checked, &outcome, options.format)
            });
            let kept = keeping.kept;
            if written.is_err() {
                recorded();
                let error = stream.error.unwrap_or_else(|| std::io::Error::other("formatting failed"));
                return Err(Error::output(error));
            }
            // The human format says how many files came from the cache; a report that says
            // fewer than all would not be what the next run says.
            let complete = !human || checked.report.cached == checked.report.checked;
            let packed = kept
                .filter(|_| complete)
                .and_then(|kept| timed(context, "pack report", || reuse::pack(kept.as_bytes(), limit)));
            recorded();
            if let Some(packed) = packed {
                let failed =
                    (!outcome.summary.passed()).then(|| outcome.summary.gate.clone().unwrap_or_default());
                timed(context, "save report", || {
                    reuse::save_packed(&state, key, &packed, failed.as_deref(), &notes);
                });
            }
        } else {
            let mut stream = report::Stream { inner: out, error: None };
            let written = timed(context, "write", || {
                if rich {
                    let links = console.links(&tree.root);
                    let look = console.look(links.as_deref());
                    report::terminal(&mut stream, &tree, checked, &outcome, &look, start.elapsed())
                } else if let Some(body) = json_body {
                    body.iter().try_for_each(|piece| stream.write_str(piece))?;
                    stream.write_str(note_lines)
                } else if all_lines {
                    crate::last::write_json_batches(&mut stream, checked)?;
                    stream.write_str(note_lines)
                } else {
                    report::render_to(&mut stream, &tree, checked, &outcome, options.format)
                }
            });
            recorded();
            if written.is_err() {
                let error = stream.error.unwrap_or_else(|| std::io::Error::other("formatting failed"));
                return Err(Error::output(error));
            }
        }
        Ok(outcome)
    })?;
    if let Some(push) = push {
        // What the push says goes to standard error, so the report stays parseable. The rule
        // tier of --tier is the check's; the push sends the findings of the configured tier.
        out.flush().map_err(Error::output)?;
        let mut log = std::io::stderr();
        if !options.choice.is_empty() || !target.scope.is_empty() {
            // The cache is held by one tree at a time.
            drop(tree);
            let whole = Target { root: target.root.clone(), scope: Vec::new() };
            crate::remote::push(&whole, push, context, &mut log)?;
        } else {
            crate::remote::push_checked(&tree, checked, push, &mut log)?;
        }
    }
    if outcome.summary.passed() { Ok(()) } else { Err(Error::Gate(outcome.summary.gate.unwrap_or_default())) }
}

/// Writes the findings of the tree to a baseline file.
pub(crate) fn baseline(
    target: &Target,
    output: Option<&str>,
    context: &Context,
    out: &mut dyn Write,
) -> Result<(), Error> {
    let console = &context.console;
    let rules = checker();
    let tree = Tree::open(&target.root, &rules, context, &Choice::default())?;
    let checked = tree.check(&target.scope)?;
    let file = output.map_or_else(
        || target.root.join(tree.config.baseline.as_deref().unwrap_or(BASELINE_FILE)),
        PathBuf::from,
    );
    let baseline = Baseline::of(&checked.all);
    fs::write(&file, baseline.encode()).map_err(|e| Error::Io(file.clone(), e))?;
    if !console.rich() {
        let n = baseline.len();
        return writeln!(
            out,
            "wrote {n} {} to {}",
            crate::console::noun(n, "finding", "findings"),
            file.display()
        )
        .map_err(Error::output);
    }
    let look = console.look(None);
    let mut text = String::new();
    let _ = tx0_diagnostics::paint(&mut text, &look, tx0_diagnostics::Paint::BoldGreen, "✔");
    let shown = file.strip_prefix(&tree.root).unwrap_or(&file).display().to_string();
    let _ =
        writeln!(text, " wrote {} to {shown}", crate::console::plural(baseline.len(), "finding", "findings"));
    let _ = report::hint(&mut text, &look, "`tx0 check --new` reports only the findings that are not in it");
    out.write_all(text.as_bytes()).map_err(Error::output)
}

pub(crate) fn load_config(root: &Path, checker: &Checker) -> Result<Config, Error> {
    read_config(root, checker).map(|(config, _)| config)
}

/// The configuration of `root` and the text it was read from, empty without `tx0.toml`.
fn read_config(root: &Path, checker: &Checker) -> Result<(Config, String), Error> {
    let path = root.join(CONFIG_FILE);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok((Config::default(), String::new()));
        }
        Err(error) => return Err(Error::Io(path, error)),
    };
    let config = Config::parse(&text)
        .map_err(|errors| Error::Config(path.clone(), errors.iter().map(ToString::to_string).collect()))?;
    let problems = if config.names_rules() { config.check(checker.catalog()) } else { Vec::new() };
    if problems.is_empty() {
        Ok((config, text))
    } else {
        Err(Error::Config(path, problems.iter().map(ToString::to_string).collect()))
    }
}

/// Which rules `tx0 rules` lists: those of some packs, of one depth, and of one preset.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RuleFilter {
    /// `*`, `theme/*` or a pack id.
    pub(crate) pack: Option<String>,
    pub(crate) depth: Option<Depth>,
    /// The name of a preset, such as `owasp-top-10`.
    pub(crate) preset: Option<String>,
}

impl RuleFilter {
    /// Takes `--pack`, `--depth` and `--preset` out of `args`.
    pub(crate) fn parse(args: &mut Vec<&str>) -> Result<Self, Error> {
        let pack = crate::take_text(args, "--pack")?
            .map(|p| packs::normalize_pattern(p).map_err(Error::Usage))
            .transpose()?;
        let depth = crate::take_text(args, "--depth")?
            .map(|d| {
                Depth::parse(d).ok_or_else(|| {
                    Error::Usage(format!("unknown depth `{d}`, expected fast, project or deep"))
                })
            })
            .transpose()?;
        let preset = crate::take_text(args, "--preset")?.map(str::to_owned);
        Ok(Self { pack, depth, preset })
    }

    /// The preset the filter names, or an error that suggests the closest one.
    fn preset<'c>(&self, catalog: &'c tx0_config::Catalog) -> Result<Option<&'c tx0_config::Preset>, Error> {
        let Some(name) = self.preset.as_deref() else { return Ok(None) };
        catalog.preset(name).map(Some).ok_or_else(|| {
            let names: Vec<&str> = catalog.presets().map(|p| p.name.as_str()).collect();
            let hint = tx0_config::closest(name, names.iter().copied()).map_or_else(
                || format!(", expected one of {}", names.join(", ")),
                |close| format!("; did you mean `{close}`?"),
            );
            Error::Usage(format!("unknown preset `{name}`{hint}"))
        })
    }

    fn keeps(
        &self,
        rule: &tx0_config::RuleInfo,
        pack: &tx0_config::Pack,
        preset: Option<&tx0_config::Preset>,
    ) -> bool {
        self.pack.as_deref().is_none_or(|p| packs::pattern_matches(p, pack.id))
            && self.depth.is_none_or(|d| d == rule.depth)
            && preset.is_none_or(|p| p.selects(rule))
    }
}

/// The installed rules, one per line: as JSON objects for tools, or as aligned columns. With
/// a path, also whether each rule runs on it.
///
/// With a path, only the rules that run on it unless `all` is set: there are thousands of
/// rules, and most are for other languages.
pub(crate) fn rules_listing(
    root: &Path,
    path: Option<&str>,
    all: bool,
    filter: &RuleFilter,
    choice: &Choice,
    json: bool,
) -> Result<String, Error> {
    rules_listing_with(&checker(), root, path, all, filter, choice, json)
}

/// [`rules_listing`] with a checker that is already built.
pub(crate) fn rules_listing_with(
    checker: &Checker,
    root: &Path,
    path: Option<&str>,
    all: bool,
    filter: &RuleFilter,
    choice: &Choice,
    json: bool,
) -> Result<String, Error> {
    let mut out = String::new();
    for RuleRow { rule, pack, runs, .. } in rule_rows(checker, root, path, filter, choice)? {
        if runs == Some(false) && !all {
            continue;
        }
        if json {
            let mut members = vec![
                ("id".to_owned(), Value::String(rule.id.clone())),
                ("pack".to_owned(), Value::String(pack.id.into())),
                ("depth".to_owned(), Value::String(rule.depth.as_str().into())),
                ("tier".to_owned(), Value::String(rule.tier.as_str().into())),
                ("level".to_owned(), Value::String(rule.level.as_str().into())),
                ("summary".to_owned(), Value::String(rule.summary.clone())),
            ];
            members.extend(runs.map(|r| ("runs".to_owned(), Value::Bool(r))));
            let _ = writeln!(out, "{}", Value::Object(members).to_json());
        } else {
            let runs = match runs {
                Some(true) => "  runs",
                Some(false) => "  off ",
                None => "",
            };
            let _ = writeln!(
                out,
                "{:<32} {:<28} {:<7} {:<12} {:<8}{runs}  {}",
                rule.id,
                pack.id,
                rule.depth.as_str(),
                rule.tier.as_str(),
                rule.level.as_str(),
                rule.summary
            );
        }
    }
    Ok(out)
}

/// An installed rule as the listings show it, with whether it runs on a path.
pub(crate) struct RuleRow<'c> {
    pub(crate) rule: &'c tx0_config::RuleInfo,
    pub(crate) pack: &'static tx0_config::Pack,
    /// With a path: whether the rule runs on it.
    pub(crate) runs: Option<bool>,
    /// With a path: the level the configuration gives the rule there.
    pub(crate) level: Option<tx0_config::Level>,
}

/// The installed rules the filter keeps, in the order of the catalog, with whether each
/// runs on `path`.
pub(crate) fn rule_rows<'c>(
    checker: &'c Checker,
    root: &Path,
    path: Option<&str>,
    filter: &RuleFilter,
    choice: &Choice,
) -> Result<Vec<RuleRow<'c>>, Error> {
    let mut config = load_config(root, checker)?;
    choice.apply(&mut config)?;
    // A rule runs on a file only if the file is configured for it and its pack or an overlay
    // that handles the file brings it.
    let preset = filter.preset(checker.catalog())?;
    let mut rows = Vec::new();
    for (rule, pack) in checker.catalog().rules_with_packs() {
        if !filter.keeps(rule, pack, preset) {
            continue;
        }
        let effective = path.and_then(|p| Some((p, resolve_rule(checker.catalog(), &config, p, &rule.id)?)));
        let runs = effective.as_ref().map(|(p, e)| e.enabled() && checker.may_run(&rule.id, p));
        let level = effective.map(|(_, e)| e.level);
        rows.push(RuleRow { rule, pack, runs, level });
    }
    Ok(rows)
}

/// What decides for one pack: the tier its rules run up to and the deepest that run, each
/// with where it is set.
pub(crate) struct PackState {
    pub(crate) tier: String,
    pub(crate) tier_from: String,
    pub(crate) depth: Option<Depth>,
    pub(crate) depth_from: String,
}

/// Where a setting of packs or depth is, in words: a line of `tx0.toml`, a profile or the
/// command line.
pub(crate) fn origin_text(origin: &Origin, at: Option<tx0_toml::Position>) -> String {
    match origin {
        Origin::File => at.map_or_else(|| CONFIG_FILE.to_owned(), |at| format!("{CONFIG_FILE}:{}", at.line)),
        Origin::Profile(name) => format!("profile {name}"),
        Origin::Agent => "the security hints of agent checks ([hook] security-hints)".to_owned(),
        Origin::Command => "--use".to_owned(),
    }
}

/// The tier and depth `config` chooses for `pack`.
pub(crate) fn pack_state(config: &Config, pack: &tx0_config::Pack) -> PackState {
    let best = |want: &dyn Fn(&tx0_config::PackSetting) -> bool| {
        config
            .packs
            .iter()
            .enumerate()
            .filter(|(_, s)| want(s) && packs::pattern_matches(&s.pattern, pack.id))
            .max_by_key(|(i, s)| (origin_rank(&s.origin), packs::specificity(&s.pattern), *i))
            .map(|(_, s)| s)
    };
    let (tier, tier_from) = match best(&|s| s.selection.is_some()) {
        Some(s) => (
            s.selection.map_or_else(String::new, |sel| sel.as_str().to_owned()),
            format!("{} ({})", s.pattern, origin_text(&s.origin, s.at)),
        ),
        None => (
            config.tier.as_str().to_owned(),
            match (config.tier_profile, config.tier_at) {
                (Some(profile), _) => format!("tier of profile {profile}"),
                (None, Some(at)) => format!("tier ({CONFIG_FILE}:{})", at.line),
                (None, None) => "tier (default)".to_owned(),
            },
        ),
    };
    let cap = config
        .depth
        .iter()
        .enumerate()
        .filter_map(|(i, s)| match s.rule {
            tx0_config::DepthRule::Cap(d) => Some((i, s, d)),
            tx0_config::DepthRule::Level(..) => None,
        })
        .max_by_key(|(i, s, _)| (origin_rank(&s.origin), *i));
    let (depth, depth_from) = match best(&|s| s.depth.is_some()) {
        Some(s) => (s.depth, format!("{} ({})", s.pattern, origin_text(&s.origin, s.at))),
        None => match cap {
            Some((_, s, d)) => (Some(d), format!("[depth] ({})", origin_text(&s.origin, s.at))),
            None => (None, "every depth".to_owned()),
        },
    };
    PackState { tier, tier_from, depth, depth_from }
}

fn origin_rank(origin: &Origin) -> u8 {
    match origin {
        Origin::Profile(_) | Origin::Agent => 0,
        Origin::File => 1,
        Origin::Command => 2,
    }
}

/// The packs by theme: how many rules each has, by language, tier and depth, how many run
/// with the configuration, and the tier and depth it chooses for the pack.
pub(crate) fn packs_listing(root: &Path, choice: &Choice, json: bool) -> Result<String, Error> {
    let checker = checker();
    let mut config = load_config(root, &checker)?;
    choice.apply(&mut config)?;
    let catalog = checker.catalog();
    let mut out = String::new();
    let mut by_pack: BTreeMap<&str, Vec<&tx0_config::RuleInfo>> = BTreeMap::new();
    for (rule, pack) in catalog.rules_with_packs() {
        by_pack.entry(pack.id).or_default().push(rule);
    }
    for theme in packs::THEMES {
        if !json {
            let _ = writeln!(out, "{}  {}", theme.name, theme.description);
        }
        for pack in packs::PACKS.iter().filter(|p| p.theme() == theme.name) {
            let rules = by_pack.get(pack.id).map_or(&[][..], Vec::as_slice);
            let runs = rules
                .iter()
                .filter(|r| resolve_rule(catalog, &config, "", &r.id).is_some_and(|e| e.enabled()))
                .count();
            let state = pack_state(&config, pack);
            let mut languages: BTreeMap<&str, usize> = BTreeMap::new();
            for rule in rules {
                *languages.entry(language_of(&rule.id)).or_default() += 1;
            }
            let tiers = Tier::ALL.map(|t| rules.iter().filter(|r| r.tier == t).count());
            let depths = Depth::ALL.map(|d| rules.iter().filter(|r| r.depth == d).count());
            let depth = state.depth.map_or("deep", Depth::as_str);
            if json {
                let counts = |names: &[&str], values: &[usize]| {
                    Value::Object(
                        names.iter().zip(values).map(|(n, v)| ((*n).to_owned(), count(*v))).collect(),
                    )
                };
                let members = vec![
                    ("pack".to_owned(), Value::String(pack.id.into())),
                    ("theme".to_owned(), Value::String(theme.name.into())),
                    ("description".to_owned(), Value::String(pack.description.into())),
                    ("rules".to_owned(), count(rules.len())),
                    ("runs".to_owned(), count(runs)),
                    ("tier".to_owned(), Value::String(state.tier.clone())),
                    ("tier_from".to_owned(), Value::String(state.tier_from.clone())),
                    ("depth".to_owned(), Value::String(depth.into())),
                    ("depth_from".to_owned(), Value::String(state.depth_from.clone())),
                    ("by_tier".to_owned(), counts(&Tier::ALL.map(Tier::as_str), &tiers)),
                    ("by_depth".to_owned(), counts(&Depth::ALL.map(Depth::as_str), &depths)),
                    (
                        "by_language".to_owned(),
                        Value::Object(languages.iter().map(|(l, n)| ((*l).to_owned(), count(*n))).collect()),
                    ),
                ];
                let _ = writeln!(out, "{}", Value::Object(members).to_json());
                continue;
            }
            let name = pack.id.split_once('/').map_or(pack.id, |(_, n)| n);
            let languages: Vec<String> = languages.iter().map(|(l, n)| format!("{l} {n}")).collect();
            let _ = writeln!(
                out,
                "  {name:<22} {:>4} rules {:>4} run  tier {:<11} depth {:<7}  {}",
                rules.len(),
                runs,
                state.tier,
                depth,
                pack.description
            );
            let _ = writeln!(
                out,
                "  {:<22} by tier {} | by depth {} | {}",
                "",
                tiers.iter().map(ToString::to_string).collect::<Vec<_>>().join("/"),
                depths.iter().map(ToString::to_string).collect::<Vec<_>>().join("/"),
                if languages.is_empty() { "no rules yet".to_owned() } else { languages.join(", ") }
            );
        }
    }
    presets_listing(&mut out, catalog, &config, json);
    if !json {
        let _ = writeln!(
            out,
            "\nby tier counts default/recommended/strict/all; by depth fast/project/deep.\n\
             Choose packs in [packs] of {CONFIG_FILE} or with --use, such as --use security:all,style:off,\n\
             and presets with a list such as presets = [\"owasp-top-10\"] at the top of {CONFIG_FILE}."
        );
    }
    Ok(out)
}

/// The presets of `tx0 packs`: how many rules each selects, how many of them run, and whether
/// the configuration chooses it.
fn presets_listing(out: &mut String, catalog: &tx0_config::Catalog, config: &Config, json: bool) {
    let chosen: Vec<&str> = config.presets.iter().map(|(name, _)| name.as_str()).collect();
    if !json {
        let _ = writeln!(out, "presets  Rules by the weaknesses of a published list, whatever their tier");
    }
    for preset in catalog.presets() {
        let selected: Vec<&tx0_config::RuleInfo> = catalog.rules().filter(|r| preset.selects(r)).collect();
        let runs = selected
            .iter()
            .filter(|r| resolve_rule(catalog, config, "", &r.id).is_some_and(|e| e.enabled()))
            .count();
        let on = chosen.contains(&preset.name.as_str());
        if json {
            let members = vec![
                ("preset".to_owned(), Value::String(preset.name.clone())),
                ("description".to_owned(), Value::String(preset.description.clone())),
                ("rules".to_owned(), count(selected.len())),
                ("runs".to_owned(), count(runs)),
                ("chosen".to_owned(), Value::Bool(on)),
            ];
            let _ = writeln!(out, "{}", Value::Object(members).to_json());
        } else {
            let _ = writeln!(
                out,
                "  {:<22} {:>4} rules {:>4} run  {:<25}  {}",
                preset.name,
                selected.len(),
                runs,
                if on { "chosen in presets" } else { "not chosen" },
                preset.description
            );
        }
    }
}

/// A count as a JSON number.
fn count(n: usize) -> Value {
    Value::Number(tx0_json::Number::from(i64::try_from(n).unwrap_or(i64::MAX)))
}

/// The language of a rule, from its id: `go` for `tx0/go:x`.
pub(crate) fn language_of(id: &str) -> &str {
    let package = id.split_once(':').map_or(id, |(p, _)| p);
    package.rsplit('/').next().unwrap_or(package)
}

/// Why a rule runs on a file or not, step by step, naming lines of `tx0.toml`.
pub(crate) fn why(root: &Path, rule: &str, path: &str) -> Result<String, Error> {
    why_with(&checker(), root, rule, path)
}

/// [`why`] with a checker that is already built.
pub(crate) fn why_with(checker: &Checker, root: &Path, rule: &str, path: &str) -> Result<String, Error> {
    let config = load_config(root, checker)?;
    let effective = resolve_rule(checker.catalog(), &config, path, rule)
        .ok_or_else(|| Error::Usage(format!("no rule `{rule}` is installed")))?;
    let mut out = format!("{rule} on {path}: {}\n", effective.level.as_str());
    for reason in &effective.because {
        let _ = writeln!(out, "  {}", reason_text(reason));
    }
    for (name, value) in &effective.params {
        let _ = writeln!(out, "  parameter {name} = {}", param_value(value));
    }
    // The hook resolves the rule again when [hook] names a profile of its own.
    if let Some((profile, at)) = config.hook_profile {
        let mut hooked = config.clone();
        Choice::default().for_hook().apply(&mut hooked)?;
        let hook = resolve_rule(checker.catalog(), &hooked, path, rule)
            .ok_or_else(|| Error::Usage(format!("no rule `{rule}` is installed")))?;
        let verdict = match (hook.enabled(), effective.enabled()) {
            (true, true) => "runs there too",
            (true, false) => "runs there",
            (false, true) => "does not run there",
            (false, false) => "does not run there either",
        };
        let _ = writeln!(
            out,
            "tx0 hook checks with the profile `{profile}` of [hook] (line {} of {CONFIG_FILE}): the rule {verdict}",
            at.line
        );
        if hook.enabled() != effective.enabled() {
            for reason in &hook.because {
                let _ = writeln!(out, "  {}", reason_text(reason));
            }
        }
    }
    Ok(out)
}

/// One step of the resolution of a rule, in words.
pub(crate) fn reason_text(reason: &Reason) -> String {
    let included = |yes: bool| if yes { "includes" } else { "leaves out" };
    match reason {
        Reason::Tier { rule_tier, configured, at } => {
            let place = at.map_or_else(
                || "by default".to_owned(),
                |at| format!("at line {} of {CONFIG_FILE}", at.line),
            );
            format!("the rule is in tier `{rule_tier}`, the project uses `{configured}` ({place})")
        }
        Reason::ProfileTier { rule_tier, configured, profile } => {
            format!("the rule is in tier `{rule_tier}`, the profile `{profile}` uses `{configured}`")
        }
        Reason::Preset { name, at } => format!("preset `{name}` includes it (line {})", at.line),
        Reason::Pack { pack, pattern, selection, rule_tier, at, origin } => format!(
            "the rule is in pack `{pack}`; `{pattern}` = \"{selection}\" ({}) {} tier `{rule_tier}`",
            origin_text(origin, *at),
            included(selection.includes(*rule_tier))
        ),
        Reason::DepthLevel { depth, selection, rule_tier, at, origin } => format!(
            "the rule is {depth}; {depth} = \"{selection}\" in [depth] ({}) {} tier `{rule_tier}`",
            origin_text(origin, *at),
            included(selection.includes(*rule_tier))
        ),
        Reason::DepthCap { rule_depth, cap, pattern, at, origin } => {
            let from = match pattern {
                Some(pattern) => format!("depth of `{pattern}` in [packs] ({})", origin_text(origin, *at)),
                None => format!("default in [depth] ({})", origin_text(origin, *at)),
            };
            let verdict = if rule_depth > cap { "so it does not run" } else { "within it" };
            format!("the rule is {rule_depth}; the deepest that run is {cap}, from the {from}, {verdict}")
        }
        Reason::Rule { pattern, at } => format!("`{pattern}` in [rules] (line {})", at.line),
        Reason::Override { pattern, at, override_at } => {
            format!("`{pattern}` in the override at line {} (line {})", override_at.line, at.line)
        }
        Reason::Excluded { glob } => format!("the file matches `{glob}` in exclude"),
    }
}

pub(crate) fn param_value(value: &ParamValue) -> String {
    match value {
        ParamValue::Integer(n) => n.to_string(),
        ParamValue::Bool(b) => b.to_string(),
        ParamValue::String(s) => format!("{s:?}"),
        ParamValue::List(items) => format!("{items:?}"),
    }
}

#[cfg(test)]
mod pack_tests;

#[cfg(test)]
mod tests {
    use tx0_diagnostics::{Finding, Severity, Span, finding_ids};
    use tx0_fingerprint::Fingerprint;

    #[test]
    fn ids_taken_on_all_cores_are_the_ids_taken_on_one() {
        let findings: Vec<Finding> = (0..super::ID_CHUNK * 2 + 77)
            .map(|i| Finding {
                rule: "tx0/go:r".to_owned(),
                severity: Severity::Note,
                path: format!("p{}.go", i / 100),
                span: Span { start: 0, end: 1 },
                message: String::new(),
                labels: Vec::new(),
                notes: Vec::new(),
                fix: None,
                // Some identities repeat, so ids that share their first symbols are made too.
                identity: Fingerprint::of_bytes("test", &(i % 5000).to_le_bytes()),
            })
            .collect();
        assert_eq!(super::ids_of(&findings), finding_ids(&findings));
    }
}
