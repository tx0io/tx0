//! Deciding for a single path whether it belongs to the tree, without walking the tree.
//!
//! A [`Scope`] answers the same question as a full walk would, for one path at a time: it
//! reads the ignore files along the path once and keeps them, and it knows the paths git
//! tracks. Together with change notifications this lets an index be kept current by looking
//! only at the paths that changed.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use crate::ignore::Rules;
use crate::walk::{Filter, ignored};
use crate::{Options, git};

#[derive(Debug)]
pub struct Scope {
    root: PathBuf,
    options: Options,
    /// The paths git tracks, read when an ignore rule first matches: most paths are not
    /// ignored, and for them the answer does not depend on git's index.
    filter: OnceLock<Filter>,
    /// Rules of each directory read so far, `None` where there is no ignore file.
    rules: BTreeMap<String, Option<Arc<Rules>>>,
}

impl Scope {
    /// A scope of the tree at `root`. Ignore files and the paths git tracks are read when
    /// first needed.
    #[must_use]
    pub fn new(root: &Path, options: Options) -> Self {
        Self { root: root.to_owned(), options, filter: OnceLock::new(), rules: BTreeMap::new() }
    }

    fn filter(&self) -> &Filter {
        self.filter.get_or_init(|| {
            let tracked = if self.options.ignore_files {
                git::tracked_paths(&self.root).unwrap_or_default()
            } else {
                Vec::new()
            };
            Filter { tracked }
        })
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    #[must_use]
    pub fn options(&self) -> Options {
        self.options
    }

    /// Whether a full walk would list this file, or enter this directory.
    pub fn includes(&mut self, path: &str, is_dir: bool) -> bool {
        let parts: Vec<&str> = path.split('/').collect();
        if parts.iter().any(|p| p.is_empty() || *p == ".git") {
            return false;
        }
        let mut chain: Vec<(usize, Arc<Rules>)> = Vec::new();
        if self.options.ignore_files {
            chain.extend(self.rules_of(".git/info/exclude", 0));
        }
        let mut prefix = String::new();
        let mut excluded = false;
        for (i, part) in parts.iter().enumerate() {
            if self.options.ignore_files {
                let file = format!("{prefix}.gitignore");
                chain.extend(self.rules_of(&file, prefix.len()));
            }
            let current = format!("{prefix}{part}");
            if i + 1 == parts.len() {
                return if is_dir {
                    (!excluded && !ignored(&chain, &current, true))
                        || self.filter().has_tracked_below(&current)
                } else {
                    (!excluded && !ignored(&chain, &current, false)) || self.filter().is_tracked(&current)
                };
            }
            excluded = excluded || ignored(&chain, &current, true);
            if excluded && !self.filter().has_tracked_below(&current) {
                return false;
            }
            prefix = format!("{current}/");
        }
        false
    }

    fn rules_of(&mut self, file: &str, base: usize) -> Option<(usize, Arc<Rules>)> {
        let root = &self.root;
        let rules = self
            .rules
            .entry(file.to_owned())
            .or_insert_with(|| Some(Rules::read(&root.join(file))).filter(|r| !r.is_empty()).map(Arc::new));
        rules.as_ref().map(|r| (base, Arc::clone(r)))
    }
}
