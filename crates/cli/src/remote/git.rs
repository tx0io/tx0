//! The git context of a report: commit, parents, branch, pull request, remote, whether the
//! work tree has changes, and the files changed since the merge base.
//!
//! Pull requests and branch names come from the variables of GitHub Actions, GitLab CI,
//! Bitbucket Pipelines and Azure Pipelines when they are set, since CI checks out a detached
//! commit; otherwise from git.

use std::path::Path;
use std::process::Command;

use tx0_json::Writer;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PullRequest {
    pub(crate) number: u64,
    pub(crate) base: Option<String>,
    pub(crate) head: Option<String>,
    pub(crate) title: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct GitContext {
    pub(crate) commit: Option<String>,
    pub(crate) parents: Vec<String>,
    pub(crate) branch: Option<String>,
    pub(crate) pull_request: Option<PullRequest>,
    pub(crate) remote_url: Option<String>,
    pub(crate) dirty: bool,
    pub(crate) merge_base: Option<String>,
    pub(crate) changed_files: Vec<String>,
}

impl GitContext {
    pub(crate) fn write(&self, w: &mut Writer) {
        w.begin_object();
        if let Some(commit) = &self.commit {
            w.field("commit", commit);
        }
        w.key("parents").begin_array();
        for parent in &self.parents {
            w.string(parent);
        }
        w.end_array();
        if let Some(branch) = &self.branch {
            w.field("branch", branch);
        }
        if let Some(pr) = &self.pull_request {
            w.key("pull_request").begin_object().field_number("number", pr.number);
            for (key, value) in [("base", &pr.base), ("head", &pr.head), ("title", &pr.title)] {
                if let Some(value) = value {
                    w.field(key, value);
                }
            }
            w.end_object();
        }
        if let Some(remote) = &self.remote_url {
            w.field("remote_url", remote);
        }
        w.key("dirty").boolean(self.dirty);
        if let Some(base) = &self.merge_base {
            w.field("merge_base", base);
        }
        w.key("changed_files").begin_array();
        for file in &self.changed_files {
            w.string(file);
        }
        w.end_array().end_object();
    }
}

/// What CI says about the build: the branch and the pull request.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Ci {
    pub(crate) branch: Option<String>,
    pub(crate) pull_request: Option<PullRequest>,
}

/// The branch and pull request from the variables of the CI services tx0 knows.
pub(crate) fn ci(env: &dyn Fn(&str) -> Option<String>) -> Ci {
    let var = |name: &str| env(name).map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
    let strip = |b: String| b.strip_prefix("refs/heads/").map_or(b.clone(), str::to_owned);
    let number = |v: Option<String>| v.and_then(|n| n.parse::<u64>().ok());
    if var("GITHUB_ACTIONS").is_some() {
        let event = var("GITHUB_EVENT_NAME").unwrap_or_default();
        if event.starts_with("pull_request") {
            // GITHUB_REF is refs/pull/<number>/merge.
            let number = number(var("GITHUB_REF").and_then(|r| r.split('/').nth(2).map(str::to_owned)));
            let head = var("GITHUB_HEAD_REF");
            if let Some(number) = number {
                return Ci {
                    branch: head.clone(),
                    pull_request: Some(PullRequest {
                        number,
                        base: var("GITHUB_BASE_REF"),
                        head,
                        title: None,
                    }),
                };
            }
        }
        return Ci {
            branch: var("GITHUB_REF_NAME").filter(|_| var("GITHUB_REF_TYPE").as_deref() != Some("tag")),
            pull_request: None,
        };
    }
    if var("GITLAB_CI").is_some() {
        let head = var("CI_MERGE_REQUEST_SOURCE_BRANCH_NAME");
        if let Some(number) = number(var("CI_MERGE_REQUEST_IID")) {
            return Ci {
                branch: head.clone(),
                pull_request: Some(PullRequest {
                    number,
                    base: var("CI_MERGE_REQUEST_TARGET_BRANCH_NAME"),
                    head,
                    title: var("CI_MERGE_REQUEST_TITLE"),
                }),
            };
        }
        return Ci {
            branch: var("CI_COMMIT_BRANCH")
                .or_else(|| var("CI_COMMIT_REF_NAME").filter(|_| var("CI_COMMIT_TAG").is_none())),
            pull_request: None,
        };
    }
    if var("BITBUCKET_BUILD_NUMBER").is_some() {
        let branch = var("BITBUCKET_BRANCH");
        let pull_request = number(var("BITBUCKET_PR_ID")).map(|number| PullRequest {
            number,
            base: var("BITBUCKET_PR_DESTINATION_BRANCH"),
            head: branch.clone(),
            title: None,
        });
        return Ci { branch, pull_request };
    }
    if var("TF_BUILD").is_some() {
        let pr = number(
            var("SYSTEM_PULLREQUEST_PULLREQUESTNUMBER").or_else(|| var("SYSTEM_PULLREQUEST_PULLREQUESTID")),
        );
        if let Some(number) = pr {
            let head = var("SYSTEM_PULLREQUEST_SOURCEBRANCH").map(strip);
            return Ci {
                branch: head.clone(),
                pull_request: Some(PullRequest {
                    number,
                    base: var("SYSTEM_PULLREQUEST_TARGETBRANCH").map(strip),
                    head,
                    title: None,
                }),
            };
        }
        let branch = var("BUILD_SOURCEBRANCH").filter(|b| b.starts_with("refs/heads/")).map(strip);
        return Ci { branch, pull_request: None };
    }
    Ci::default()
}

/// A remote URL without user names, passwords or tokens.
pub(crate) fn clean_remote(url: &str) -> String {
    let url = url.trim();
    if let Some(scheme_end) = url.find("://") {
        let rest = &url[scheme_end + 3..];
        let host_end = rest.find('/').unwrap_or(rest.len());
        if let Some(at) = rest[..host_end].rfind('@') {
            return format!("{}{}", &url[..scheme_end + 3], &rest[at + 1..]);
        }
    }
    url.to_owned()
}

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git").arg("-C").arg(root).args(args).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim_end().to_owned())
}

/// The git context of the work tree at `root`, or `None` outside a repository.
/// `branch` given on the command line wins over CI and git.
pub(crate) fn context(
    root: &Path,
    branch: Option<&str>,
    env: &dyn Fn(&str) -> Option<String>,
) -> Option<GitContext> {
    git(root, &["rev-parse", "--is-inside-work-tree"]).filter(|s| s == "true")?;
    let ci = ci(env);
    let mut out = GitContext { pull_request: ci.pull_request, ..GitContext::default() };
    if let Some(line) = git(root, &["rev-list", "--parents", "-n", "1", "HEAD"]) {
        let mut ids = line.split_whitespace().map(str::to_owned);
        out.commit = ids.next();
        out.parents = ids.collect();
    }
    out.branch = branch
        .map(str::to_owned)
        .or(ci.branch)
        .or_else(|| git(root, &["symbolic-ref", "--short", "-q", "HEAD"]).filter(|b| !b.is_empty()));
    out.remote_url = git(root, &["remote", "get-url", "origin"])
        .or_else(|| {
            let first = git(root, &["remote"])?.lines().next()?.to_owned();
            git(root, &["remote", "get-url", &first])
        })
        .map(|url| clean_remote(&url));
    out.dirty =
        git(root, &["status", "--porcelain", "--untracked-files=normal"]).is_some_and(|s| !s.is_empty());
    // The merge base with the target of the pull request, or with the default branch.
    let default = git(root, &["symbolic-ref", "--short", "-q", "refs/remotes/origin/HEAD"])
        .map(|r| r.trim_start_matches("origin/").to_owned());
    let target = out.pull_request.as_ref().and_then(|pr| pr.base.clone()).or(default);
    if let (Some(target), Some(_)) = (target, &out.commit)
        && out.branch.as_deref() != Some(target.as_str())
    {
        out.merge_base = [format!("origin/{target}"), target.clone()]
            .iter()
            .find_map(|rev| git(root, &["merge-base", "HEAD", rev]))
            .filter(|base| !base.is_empty());
    }
    if let Some(base) = &out.merge_base
        && let Some(list) = git(root, &["diff", "--name-only", "--no-renames", base])
    {
        out.changed_files = list.lines().map(str::to_owned).collect();
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(vars: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |name| vars.iter().find(|(n, _)| *n == name).map(|(_, v)| (*v).to_owned())
    }

    #[test]
    fn reads_pull_requests_of_each_service() {
        let github = ci(&env(&[
            ("GITHUB_ACTIONS", "true"),
            ("GITHUB_EVENT_NAME", "pull_request"),
            ("GITHUB_REF", "refs/pull/42/merge"),
            ("GITHUB_BASE_REF", "main"),
            ("GITHUB_HEAD_REF", "feature/x"),
        ]));
        assert_eq!(github.branch.as_deref(), Some("feature/x"));
        assert_eq!(
            github.pull_request,
            Some(PullRequest {
                number: 42,
                base: Some("main".into()),
                head: Some("feature/x".into()),
                title: None
            })
        );
        let push = ci(&env(&[
            ("GITHUB_ACTIONS", "true"),
            ("GITHUB_EVENT_NAME", "push"),
            ("GITHUB_REF_NAME", "main"),
        ]));
        assert_eq!((push.branch.as_deref(), push.pull_request), (Some("main"), None));
        let gitlab = ci(&env(&[
            ("GITLAB_CI", "true"),
            ("CI_MERGE_REQUEST_IID", "7"),
            ("CI_MERGE_REQUEST_TARGET_BRANCH_NAME", "develop"),
            ("CI_MERGE_REQUEST_SOURCE_BRANCH_NAME", "fix"),
            ("CI_MERGE_REQUEST_TITLE", "Fix it"),
        ]));
        assert_eq!(
            gitlab.pull_request.as_ref().map(|p| (p.number, p.title.as_deref())),
            Some((7, Some("Fix it")))
        );
        let bitbucket = ci(&env(&[
            ("BITBUCKET_BUILD_NUMBER", "3"),
            ("BITBUCKET_BRANCH", "topic"),
            ("BITBUCKET_PR_ID", "9"),
            ("BITBUCKET_PR_DESTINATION_BRANCH", "main"),
        ]));
        assert_eq!(bitbucket.pull_request.map(|p| (p.number, p.base)), Some((9, Some("main".into()))));
        let azure = ci(&env(&[
            ("TF_BUILD", "True"),
            ("SYSTEM_PULLREQUEST_PULLREQUESTID", "11"),
            ("SYSTEM_PULLREQUEST_SOURCEBRANCH", "refs/heads/topic"),
            ("SYSTEM_PULLREQUEST_TARGETBRANCH", "refs/heads/main"),
        ]));
        assert_eq!(azure.branch.as_deref(), Some("topic"));
        assert_eq!(azure.pull_request.map(|p| (p.number, p.base)), Some((11, Some("main".into()))));
        let azure_branch = ci(&env(&[("TF_BUILD", "True"), ("BUILD_SOURCEBRANCH", "refs/heads/release/1")]));
        assert_eq!(azure_branch.branch.as_deref(), Some("release/1"));
        assert_eq!(ci(&env(&[])), Ci::default());
    }

    #[test]
    fn remotes_lose_their_credentials() {
        assert_eq!(
            clean_remote("https://gitlab-ci-token:glcbt-secret@gitlab.com/acme/app.git"),
            "https://gitlab.com/acme/app.git"
        );
        assert_eq!(clean_remote("git@github.com:acme/app.git"), "git@github.com:acme/app.git");
        assert_eq!(clean_remote("ssh://git@host/acme/app"), "ssh://host/acme/app");
    }
}
