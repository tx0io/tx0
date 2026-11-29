//! GitHub Actions workflows and actions. The rules follow GitHub's guide to security
//! hardening for Actions: untrusted text of an event interpolated into a script runs as
//! code (CWE-94), workflows triggered by pull requests from forks that check out the
//! fork's code with the base repository's rights run that code (CWE-829), actions pinned to
//! a movable tag or branch run whatever the tag points at later, and permissions are
//! better granted per need. The bug rules follow the workflow syntax reference.

use std::collections::BTreeSet;

use tx0_config::{Level, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::NodeId;

use super::{documents, rule};
use crate::syntax::{Kind, Node};

pub(super) fn all() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(UnpinnedAction::new()),
        Box::new(ActionOnBranch::new()),
        Box::new(PullRequestTargetCheckout::new()),
        Box::new(ScriptInjection::new()),
        Box::new(InputInjection::new()),
        Box::new(WriteAllPermissions::new()),
        Box::new(MissingPermissions::new()),
        Box::new(SelfHostedOnPullRequests::new()),
        Box::new(UnsecureCommands::new()),
        Box::new(DisabledCommand::new()),
        Box::new(DeprecatedCommand::new()),
        Box::new(RemoteScript::new()),
        Box::new(SecretPrinted::new()),
        Box::new(PersistedCredentials::new()),
        Box::new(UnknownNeeds::new()),
        Box::new(DuplicateStepId::new()),
        Box::new(ContinueOnError::new()),
        Box::new(MissingTimeout::new()),
        Box::new(DockerFloatingTag::new()),
        Box::new(SecretsInherit::new()),
        Box::new(IfAlwaysTrue::new()),
    ]
}

/// The jobs of the workflows of a file, as (job id, job mapping, workflow).
fn jobs<'a>(cx: &Context<'a>) -> Vec<(String, Node<'a>, Node<'a>)> {
    let mut out = Vec::new();
    for workflow in documents(cx, Kind::Workflow) {
        for entry in workflow.get("jobs").into_iter().flat_map(Node::entries) {
            if let Some(job) = entry.value.filter(|j| j.is_mapping()) {
                out.push((entry.key.clone(), job, workflow));
            }
        }
    }
    out
}

/// The steps of the jobs of workflows and of composite actions.
fn steps<'a>(cx: &Context<'a>) -> Vec<Node<'a>> {
    let mut out: Vec<Node<'a>> = jobs(cx)
        .into_iter()
        .flat_map(|(_, job, _)| job.get("steps").into_iter().flat_map(Node::items).collect::<Vec<_>>())
        .collect();
    for action in documents(cx, Kind::Action) {
        out.extend(action.path(&["runs", "steps"]).into_iter().flat_map(Node::items));
    }
    out.retain(|s| s.is_mapping());
    out
}

/// The events that trigger a workflow.
fn triggers(workflow: Node<'_>) -> Vec<String> {
    let Some(on) = workflow.get("on").or_else(|| workflow.get("true")) else { return Vec::new() };
    if on.is_mapping() { on.entries().map(|e| e.key).collect() } else { on.strings() }
}

fn report_all(cx: &mut Context<'_>, found: Vec<(NodeId, String)>) {
    for (id, message) in found {
        let node = cx.tree().node(id);
        cx.report(node, message).emit();
    }
}

/// The action a `uses:` names, split into the action and its reference.
fn action_ref(uses: &str) -> Option<(&str, &str)> {
    if uses.starts_with("./") || uses.starts_with("docker://") {
        return None;
    }
    uses.rsplit_once('@')
}

/// The `uses:` of steps and of jobs that call reusable workflows.
fn uses<'a>(cx: &Context<'a>) -> Vec<Node<'a>> {
    let mut out: Vec<Node<'a>> = steps(cx).into_iter().filter_map(|s| s.get("uses")).collect();
    out.extend(jobs(cx).into_iter().filter_map(|(_, job, _)| job.get("uses")));
    out
}

fn is_sha(reference: &str) -> bool {
    reference.len() == 40 && reference.bytes().all(|b| b.is_ascii_hexdigit())
}

rule!(
    UnpinnedAction,
    "actions:unpinned-action",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-829"],
    "A workflow runs a third-party action by a tag or branch, which its owner can move to other code",
    |cx| {
        let found = uses(cx)
            .into_iter()
            .filter_map(|node| {
                let text = node.scalar()?;
                let (action, reference) = action_ref(&text)?;
                let owner = action.split('/').next().unwrap_or("");
                let first_party = matches!(owner, "actions" | "github");
                (!first_party && !is_sha(reference) && !reference.contains("${{")).then(|| {
                    (node.syntax().id(), format!("`{action}@{reference}` runs whatever `{reference}` points at when the job starts; pin the full commit SHA"))
                })
            })
            .collect();
        report_all(cx, found);
    }
);

rule!(
    ActionOnBranch,
    "actions:action-on-branch",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-829"],
    "A workflow runs an action from a branch such as `main`, which changes with every push",
    |cx| {
        let found = uses(cx)
            .into_iter()
            .filter_map(|node| {
                let text = node.scalar()?;
                let (action, reference) = action_ref(&text)?;
                matches!(reference, "main" | "master" | "develop" | "dev" | "trunk" | "HEAD" | "latest")
                    .then(|| (node.syntax().id(), format!("`{action}` runs from the `{reference}` branch, which can change between two runs")))
            })
            .collect();
        report_all(cx, found);
    }
);

const PR_HEAD: &[&str] = &[
    "github.event.pull_request.head",
    "github.head_ref",
    "github.event.workflow_run.head",
    "refs/pull/",
    "github.event.issue.pull_request",
];

rule!(
    PullRequestTargetCheckout,
    "actions:privileged-checkout-of-pull-request",
    Tier::Recommended,
    Level::Error,
    &["security", "cwe-829"],
    "A workflow triggered with the base repository's rights checks out the code of a pull request",
    |cx| {
        let mut found = Vec::new();
        for (_, job, workflow) in jobs(cx) {
            let privileged: Vec<String> = triggers(workflow)
                .into_iter()
                .filter(|t| matches!(t.as_str(), "pull_request_target" | "workflow_run" | "issue_comment"))
                .collect();
            let Some(trigger) = privileged.first() else { continue };
            for step in job.get("steps").into_iter().flat_map(Node::items) {
                let checkout = step
                    .get("uses")
                    .and_then(Node::scalar)
                    .is_some_and(|u| u.starts_with("actions/checkout@"));
                let Some(reference) = step.path(&["with", "ref"]) else { continue };
                let text = reference.scalar().unwrap_or_default();
                if checkout && PR_HEAD.iter().any(|h| text.contains(h)) {
                    found.push((reference.syntax().id(), format!("a `{trigger}` workflow runs with secrets and a write token; checking out the pull request runs its code with them")));
                }
            }
        }
        report_all(cx, found);
    }
);

/// Expressions that an outsider controls: titles, bodies and branch names of issues, pull
/// requests, comments, reviews, commits and discussions.
const UNTRUSTED: &[&str] = &[
    "github.event.issue.title",
    "github.event.issue.body",
    "github.event.pull_request.title",
    "github.event.pull_request.body",
    "github.event.pull_request.head.ref",
    "github.event.pull_request.head.label",
    "github.event.pull_request.head.repo.default_branch",
    "github.event.comment.body",
    "github.event.review.body",
    "github.event.review_comment.body",
    "github.event.discussion.title",
    "github.event.discussion.body",
    "github.event.head_commit.message",
    "github.event.head_commit.author.email",
    "github.event.head_commit.author.name",
    "github.event.workflow_run.head_branch",
    "github.event.workflow_run.head_commit.message",
    "github.event.workflow_run.head_commit.author.email",
    "github.event.workflow_run.head_commit.author.name",
    "github.event.workflow_run.display_title",
    "github.event.workflow_run.pull_requests",
    "github.head_ref",
];

/// The expressions `${{ ... }}` of a text.
fn expressions(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("${{") {
        let after = &rest[start + 3..];
        let Some(end) = after.find("}}") else { break };
        out.push(after[..end].trim());
        rest = &after[end + 2..];
    }
    out
}

fn untrusted(expression: &str) -> Option<&'static str> {
    UNTRUSTED
        .iter()
        .find(|u| {
            expression.contains(*u)
                || (u.contains(".commits")
                    && expression.contains("github.event.commits")
                    && (expression.contains(".message") || expression.contains(".author")))
        })
        .copied()
        .or_else(|| {
            (expression.contains("github.event.commits")
                && (expression.contains("message") || expression.contains("author")))
            .then_some("github.event.commits")
        })
        .or_else(|| {
            (expression.contains("github.event.pages") && expression.contains("page_name"))
                .then_some("github.event.pages")
        })
}

/// The scripts of steps: `run`, and `script` of `actions/github-script`.
fn scripts<'a>(cx: &Context<'a>) -> Vec<(Node<'a>, String)> {
    steps(cx)
        .into_iter()
        .filter_map(|step| {
            let script = step.get("run").or_else(|| {
                let github_script = step
                    .get("uses")
                    .and_then(Node::scalar)
                    .is_some_and(|u| u.starts_with("actions/github-script@"));
                github_script.then(|| step.path(&["with", "script"])).flatten()
            })?;
            let text = script.scalar()?;
            Some((script, text))
        })
        .collect()
}

rule!(
    ScriptInjection,
    "actions:script-injection",
    Tier::Default,
    Level::Error,
    &["security", "cwe-94"],
    "A script interpolates text that the author of an issue, pull request or commit controls",
    |cx| {
        let found = scripts(cx)
            .into_iter()
            .filter_map(|(node, text)| {
                let source = expressions(&text).into_iter().find_map(untrusted)?;
                Some((node.syntax().id(), format!("`{source}` is pasted into the script before it runs, so its author can run commands; pass it through `env:`")))
            })
            .collect();
        report_all(cx, found);
    }
);

rule!(
    InputInjection,
    "actions:input-injection",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-94"],
    "A step of a composite action interpolates an input into its script",
    |cx| {
        let mut found = Vec::new();
        for action in documents(cx, Kind::Action) {
            for step in action.path(&["runs", "steps"]).into_iter().flat_map(Node::items) {
                let Some(run) = step.get("run") else { continue };
                let text = run.scalar().unwrap_or_default();
                if let Some(expression) = expressions(&text).into_iter().find(|e| e.contains("inputs.")) {
                    found.push((run.syntax().id(), format!("`{expression}` is pasted into the script, so a caller's value can run commands; pass it through `env:`")));
                }
            }
        }
        report_all(cx, found);
    }
);

rule!(
    WriteAllPermissions,
    "actions:write-all-permissions",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-250"],
    "A workflow or job grants its token write access to everything",
    |cx| {
        let mut found = Vec::new();
        for workflow in documents(cx, Kind::Workflow) {
            if let Some(p) = workflow.get("permissions").filter(|p| p.is("write-all")) {
                found.push((
                    p.syntax().id(),
                    "`write-all` gives the token of every job write access to the repository and more"
                        .to_owned(),
                ));
            }
        }
        for (id, job, _) in jobs(cx) {
            if let Some(p) = job.get("permissions").filter(|p| p.is("write-all")) {
                found.push((
                    p.syntax().id(),
                    format!("job `{id}` gives its token write access to everything"),
                ));
            }
        }
        report_all(cx, found);
    }
);

rule!(
    MissingPermissions,
    "actions:missing-permissions",
    Tier::Strict,
    Level::Note,
    &["security"],
    "A workflow does not set the permissions of its token, so it gets the repository's default",
    |cx| {
        let mut found = Vec::new();
        for workflow in documents(cx, Kind::Workflow) {
            if workflow.get("permissions").is_some() {
                continue;
            }
            let all_jobs_set =
                workflow.get("jobs").into_iter().flat_map(Node::entries).all(|e| {
                    e.value.is_some_and(|j| j.get("permissions").is_some() || j.get("uses").is_some())
                });
            if !all_jobs_set {
                let at = workflow.entry("jobs").map_or(workflow.syntax(), |e| e.node);
                found.push((
                    at.id(),
                    "no `permissions:` is set, so the token has the repository's default rights".to_owned(),
                ));
            }
        }
        report_all(cx, found);
    }
);

rule!(
    SelfHostedOnPullRequests,
    "actions:self-hosted-runner-on-pull-requests",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "A job runs pull request code on a self-hosted runner, which keeps state between jobs",
    |cx| {
        let mut found = Vec::new();
        for (id, job, workflow) in jobs(cx) {
            let public = triggers(workflow)
                .iter()
                .any(|t| matches!(t.as_str(), "pull_request" | "pull_request_target"));
            let Some(runs_on) = job.get("runs-on") else { continue };
            let labels = if runs_on.is_mapping() {
                runs_on.get("labels").map(Node::strings).unwrap_or_default()
            } else {
                runs_on.strings()
            };
            if public && labels.iter().any(|l| l == "self-hosted") {
                found.push((
                    runs_on.syntax().id(),
                    format!("job `{id}` runs code of pull requests on a self-hosted machine"),
                ));
            }
        }
        report_all(cx, found);
    }
);

/// Every `env` mapping of workflows, jobs and steps.
fn envs<'a>(cx: &Context<'a>) -> Vec<Node<'a>> {
    let mut out: Vec<Node<'a>> =
        documents(cx, Kind::Workflow).into_iter().filter_map(|w| w.get("env")).collect();
    out.extend(jobs(cx).into_iter().filter_map(|(_, j, _)| j.get("env")));
    out.extend(steps(cx).into_iter().filter_map(|s| s.get("env")));
    out
}

rule!(
    UnsecureCommands,
    "actions:unsecure-commands-allowed",
    Tier::Recommended,
    Level::Error,
    &["security", "cwe-94"],
    "A workflow turns the disabled `set-env` and `add-path` commands back on",
    |cx| {
        let found = envs(cx)
            .into_iter()
            .filter_map(|env| {
                let entry = env.entry("ACTIONS_ALLOW_UNSECURE_COMMANDS")?;
                entry.value.is_some_and(super::super::syntax::Node::is_true).then(|| {
                    (
                        entry.node.id(),
                        "any output line can now set environment variables of later steps".to_owned(),
                    )
                })
            })
            .collect();
        report_all(cx, found);
    }
);

fn script_containing(cx: &mut Context<'_>, needles: &[&str], message: &str) {
    let found = scripts(cx)
        .into_iter()
        .filter_map(|(node, text)| {
            needles
                .iter()
                .find(|n| text.contains(*n))
                .map(|n| (node.syntax().id(), message.replace("{}", n.trim())))
        })
        .collect();
    report_all(cx, found);
}

rule!(
    DisabledCommand,
    "actions:disabled-workflow-command",
    Tier::Default,
    Level::Error,
    &["bug"],
    "A script uses the `set-env` or `add-path` workflow command, which GitHub disabled",
    |cx| script_containing(
        cx,
        &["::set-env ", "::add-path::"],
        "`{}` no longer works; write to `$GITHUB_ENV` or `$GITHUB_PATH`"
    )
);

rule!(
    DeprecatedCommand,
    "actions:deprecated-workflow-command",
    Tier::Strict,
    Level::Note,
    &["maintainability"],
    "A script uses the deprecated `set-output` or `save-state` workflow command",
    |cx| script_containing(
        cx,
        &["::set-output ", "::save-state "],
        "`{}` is deprecated; write to `$GITHUB_OUTPUT` or `$GITHUB_STATE`"
    )
);

rule!(
    RemoteScript,
    "actions:remote-script-into-shell",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-494"],
    "A script pipes a download straight into a shell",
    |cx| {
        let found = steps(cx)
            .into_iter()
            .filter_map(|step| {
                let run = step.get("run")?;
                let text = run.scalar()?;
                let piped = text.lines().any(|line| {
                    let downloads = line.contains("curl ") || line.contains("wget ");
                    let shell = line.split('|').skip(1).any(|part| {
                        let program = part.split_whitespace().find(|w| *w != "sudo").unwrap_or("");
                        matches!(
                            program.rsplit('/').next().unwrap_or(""),
                            "sh" | "bash" | "zsh" | "python" | "python3"
                        )
                    });
                    downloads && shell
                });
                piped.then(|| {
                    (
                        run.syntax().id(),
                        "the downloaded script runs without any check of what was downloaded".to_owned(),
                    )
                })
            })
            .collect();
        report_all(cx, found);
    }
);

rule!(
    SecretPrinted,
    "actions:secret-printed",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-532"],
    "A script prints a secret to the log",
    |cx| {
        let found = scripts(cx)
            .into_iter()
            .filter_map(|(node, text)| {
                let line = text.lines().find(|line| {
                    let trimmed = line.trim_start();
                    (trimmed.starts_with("echo ") || trimmed.starts_with("printf "))
                        && line.contains("secrets.")
                        && !line.contains('>')
                        && !line.contains('|')
                })?;
                let secret = expressions(line).into_iter().find(|e| e.starts_with("secrets."))?;
                Some((
                    node.syntax().id(),
                    format!("`{secret}` is printed; masking fails for any changed form of it"),
                ))
            })
            .collect();
        report_all(cx, found);
    }
);

rule!(
    PersistedCredentials,
    "actions:checkout-persists-credentials",
    Tier::Strict,
    Level::Note,
    &["security"],
    "actions/checkout leaves the job's token in the repository's git configuration",
    |cx| {
        let found = steps(cx)
            .into_iter()
            .filter_map(|step| {
                let uses = step.get("uses")?;
                let checkout = uses.scalar()?.starts_with("actions/checkout@");
                let off = step
                    .path(&["with", "persist-credentials"])
                    .is_some_and(super::super::syntax::Node::is_false);
                (checkout && !off).then(|| {
                    (
                        uses.syntax().id(),
                        "the token stays in `.git/config` for later steps and any upload of the directory"
                            .to_owned(),
                    )
                })
            })
            .collect();
        report_all(cx, found);
    }
);

rule!(
    UnknownNeeds,
    "actions:unknown-needs",
    Tier::Default,
    Level::Error,
    &["bug"],
    "A job needs a job that the workflow does not define",
    |cx| {
        let mut found = Vec::new();
        for workflow in documents(cx, Kind::Workflow) {
            let ids: BTreeSet<String> =
                workflow.get("jobs").into_iter().flat_map(Node::entries).map(|e| e.key).collect();
            for entry in workflow.get("jobs").into_iter().flat_map(Node::entries) {
                let Some(needs) = entry.value.and_then(|j| j.get("needs")) else { continue };
                for need in needs.strings() {
                    if !ids.contains(&need) && !need.contains("${{") {
                        found.push((
                            needs.syntax().id(),
                            format!(
                                "job `{}` needs `{need}`, which is not a job of this workflow",
                                entry.key
                            ),
                        ));
                    }
                }
            }
        }
        report_all(cx, found);
    }
);

rule!(
    DuplicateStepId,
    "actions:duplicate-step-id",
    Tier::Default,
    Level::Error,
    &["bug"],
    "Two steps of a job have the same id",
    |cx| {
        let mut found = Vec::new();
        for (job_id, job, _) in jobs(cx) {
            let mut seen = BTreeSet::new();
            for step in job.get("steps").into_iter().flat_map(Node::items) {
                let Some(id) = step.get("id") else { continue };
                let Some(text) = id.scalar() else { continue };
                if !text.contains("${{") && !seen.insert(text.clone()) {
                    found.push((
                        id.syntax().id(),
                        format!("step id `{text}` is used twice in job `{job_id}`"),
                    ));
                }
            }
        }
        report_all(cx, found);
    }
);

rule!(
    ContinueOnError,
    "actions:continue-on-error",
    Tier::Strict,
    Level::Note,
    &["maintainability"],
    "A job or step continues when it fails, so its failure does not fail the workflow",
    |cx| {
        let mut found: Vec<(NodeId, String)> = Vec::new();
        for (id, job, _) in jobs(cx) {
            if let Some(v) = job.get("continue-on-error").filter(|v| v.is_true()) {
                found.push((v.syntax().id(), format!("a failure of job `{id}` goes unnoticed")));
            }
        }
        for step in steps(cx) {
            if let Some(v) = step.get("continue-on-error").filter(|v| v.is_true()) {
                found.push((v.syntax().id(), "a failure of this step goes unnoticed".to_owned()));
            }
        }
        report_all(cx, found);
    }
);

rule!(
    MissingTimeout,
    "actions:missing-timeout",
    Tier::Strict,
    Level::Note,
    &["performance"],
    "A job sets no timeout, so a hung job runs for six hours",
    |cx| {
        let found = jobs(cx)
            .into_iter()
            .filter(|(_, job, _)| job.get("timeout-minutes").is_none() && job.get("uses").is_none())
            .filter_map(|(id, job, _)| {
                job.syntax()
                    .parent()?
                    .parent()
                    .map(|entry| (entry.id(), format!("job `{id}` has no `timeout-minutes`")))
            })
            .collect();
        report_all(cx, found);
    }
);

rule!(
    DockerFloatingTag,
    "actions:docker-action-floating-tag",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-829"],
    "A step runs a container image by its `latest` tag or by no tag",
    |cx| {
        let found = uses(cx)
            .into_iter()
            .filter_map(|node| {
                let text = node.scalar()?;
                let image = text.strip_prefix("docker://")?;
                let last = image.rsplit('/').next().unwrap_or(image);
                let floating =
                    !image.contains('@') && last.rsplit_once(':').is_none_or(|(_, tag)| tag == "latest");
                floating.then(|| (node.syntax().id(), format!("`{image}` may be another image at each run")))
            })
            .collect();
        report_all(cx, found);
    }
);

rule!(
    SecretsInherit,
    "actions:secrets-inherit",
    Tier::Strict,
    Level::Note,
    &["security"],
    "A job passes every secret of the repository to a reusable workflow",
    |cx| {
        let found = jobs(cx)
            .into_iter()
            .filter_map(|(id, job, _)| {
                let secrets = job.get("secrets").filter(|s| s.is("inherit"))?;
                Some((
                    secrets.syntax().id(),
                    format!(
                        "job `{id}` hands all secrets to the called workflow instead of the ones it needs"
                    ),
                ))
            })
            .collect();
        report_all(cx, found);
    }
);

/// Whether an `if:` is always true: text around or between `${{ }}` makes the whole a
/// non-empty string, which counts as true.
fn always_true(condition: &str) -> bool {
    let trimmed = condition.trim();
    let count = trimmed.matches("${{").count();
    count > 1 || (count == 1 && !(trimmed.starts_with("${{") && trimmed.ends_with("}}")))
}

rule!(
    IfAlwaysTrue,
    "actions:condition-always-true",
    Tier::Default,
    Level::Error,
    &["bug"],
    "An `if:` mixes `${{ }}` with other text, which makes it a non-empty string that is always true",
    |cx| {
        let mut conditions: Vec<Node<'_>> =
            jobs(cx).into_iter().filter_map(|(_, j, _)| j.get("if")).collect();
        conditions.extend(steps(cx).into_iter().filter_map(|s| s.get("if")));
        let found = conditions
            .into_iter()
            .filter_map(|c| {
                let text = c.scalar()?;
                always_true(&text).then(|| {
                    (
                        c.syntax().id(),
                        "the condition is a string with text outside `${{ }}`, so it is always true"
                            .to_owned(),
                    )
                })
            })
            .collect();
        report_all(cx, found);
    }
);

#[cfg(test)]
mod tests {
    use super::{always_true, expressions};

    #[test]
    fn conditions() {
        assert!(always_true("${{ a }} && ${{ b }}"));
        assert!(always_true("${{ github.ref }} == 'refs/heads/main'"));
        assert!(!always_true("${{ github.ref == 'refs/heads/main' }}"));
        assert!(!always_true("github.ref == 'x'"));
        assert_eq!(expressions("a ${{ x }} b ${{y}}"), ["x", "y"]);
    }
}
