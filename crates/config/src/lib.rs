//! The rule catalog, the `tx0.toml` configuration, and how they combine for a file.
//!
//! A [`Catalog`] describes the rules that are installed: their tier, default severity, tags
//! and parameters. A [`Config`] is what a project writes in `tx0.toml`. [`resolve`] combines
//! both for one file and says, for every rule, whether it runs, how severe its findings are,
//! with which parameters, and which lines of the configuration decided that.
//!
//! ```toml
//! tier = "recommended"
//! presets = ["owasp-top-10"]
//! exclude = ["vendor/**"]
//!
//! [rules]
//! "tx0/go:*" = "warning"
//! "tx0/go:long-function" = { level = "warning", max = 80 }
//!
//! [[overrides]]
//! paths = ["**/*_test.go"]
//! rules = { "tx0/go:unchecked-error" = "off" }
//! ```

mod catalog;
mod config;
pub mod edit;
pub mod packs;
mod quality;
mod resolve;
mod server;
mod suggest;

pub use catalog::{Area, Catalog, Param, ParamValue, Preset, RuleInfo, Tier};
pub use config::{
    AGENT_HINT_RULES, Config, ConfigError, DepthRule, DepthSetting, Gate, Level, NO_PROFILE, Origin,
    Override, PackSetting, RuleSetting, Setting,
};
pub use packs::{Depth, Pack, Profile, Selection, Theme};
pub use quality::{Conditions, CoverageReports, Duplicates};
pub use resolve::{Effective, Reason, matches_any, resolve, resolve_key, resolve_rule};
pub use server::{Server, SnippetLevel};
pub use suggest::closest;
