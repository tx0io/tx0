//! Kubernetes objects. The security rules follow the Pod Security Standards of the
//! Kubernetes documentation (privileged containers, host namespaces and paths, added
//! capabilities, running as root, unconfined seccomp and `AppArmor`, unsafe sysctls) and its
//! guidance on RBAC, Secrets and resource management; the bug rules follow the API
//! reference: names and ports that must be unique, selectors that must match their
//! template, and API versions that the API server no longer serves.

use std::collections::BTreeSet;

use tx0_config::{Level, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{documents, literal_secret, rule, secret_name};
use crate::syntax::{Kind, Node};

pub(super) fn all() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(PrivilegedContainer::new()),
        Box::new(PrivilegeEscalationAllowed::new()),
        Box::new(PrivilegeEscalationNotBlocked::new()),
        Box::new(HostPathVolume::new()),
        Box::new(RuntimeSocketMounted::new()),
        Box::new(HostNetwork::new()),
        Box::new(HostPid::new()),
        Box::new(HostIpc::new()),
        Box::new(HostPort::new()),
        Box::new(DangerousCapability::new()),
        Box::new(CapabilitiesNotDropped::new()),
        Box::new(RunsAsRoot::new()),
        Box::new(RunAsNonRootUnset::new()),
        Box::new(WritableRootFilesystem::new()),
        Box::new(MissingResourceLimits::new()),
        Box::new(MissingResourceRequests::new()),
        Box::new(ImageLatestTag::new()),
        Box::new(SecretInEnv::new()),
        Box::new(TokenAutomounted::new()),
        Box::new(DefaultNamespace::new()),
        Box::new(NodePortService::new()),
        Box::new(SeccompUnconfined::new()),
        Box::new(AppArmorUnconfined::new()),
        Box::new(ProcMountUnmasked::new()),
        Box::new(UnsafeSysctl::new()),
        Box::new(SharedProcessNamespace::new()),
        Box::new(HostProcessContainer::new()),
        Box::new(RbacWildcard::new()),
        Box::new(RbacReadsSecrets::new()),
        Box::new(RbacEscalation::new()),
        Box::new(ClusterAdminBinding::new()),
        Box::new(MissingLivenessProbe::new()),
        Box::new(MissingReadinessProbe::new()),
        Box::new(IngressWithoutTls::new()),
        Box::new(DuplicateEnvName::new()),
        Box::new(DuplicateContainerName::new()),
        Box::new(DuplicateContainerPort::new()),
        Box::new(SelectorMismatch::new()),
        Box::new(InvalidPort::new()),
        Box::new(RemovedApiVersion::new()),
        Box::new(UnknownVolumeMount::new()),
    ]
}

/// A pod template found in an object, with the object's kind.
#[derive(Clone, Copy)]
struct Pod<'a> {
    kind: &'static str,
    object: Node<'a>,
    spec: Node<'a>,
}

const WORKLOADS: &[&str] =
    &["Deployment", "StatefulSet", "DaemonSet", "ReplicaSet", "ReplicationController", "Job"];

fn kind_of(object: Node<'_>) -> String {
    object.get("kind").and_then(Node::scalar).unwrap_or_default()
}

fn objects<'a>(cx: &Context<'a>) -> Vec<Node<'a>> {
    let mut out = Vec::new();
    for document in documents(cx, Kind::Kubernetes) {
        // A List holds objects in `items`.
        if kind_of(document).ends_with("List") {
            out.extend(document.get("items").into_iter().flat_map(Node::items).filter(|n| n.is_mapping()));
        } else {
            out.push(document);
        }
    }
    out
}

fn pods<'a>(cx: &Context<'a>) -> Vec<Pod<'a>> {
    let mut out = Vec::new();
    for object in objects(cx) {
        let kind = kind_of(object);
        let spec = match kind.as_str() {
            "Pod" => object.get("spec"),
            "CronJob" => object.path(&["spec", "jobTemplate", "spec", "template", "spec"]),
            "PodTemplate" => object.path(&["template", "spec"]),
            k if WORKLOADS.contains(&k) => object.path(&["spec", "template", "spec"]),
            _ => None,
        };
        let kind: &'static str = match kind.as_str() {
            "Pod" => "Pod",
            "CronJob" => "CronJob",
            "Job" => "Job",
            "PodTemplate" => "PodTemplate",
            _ => "workload",
        };
        if let Some(spec) = spec.filter(|s| s.is_mapping()) {
            out.push(Pod { kind, object, spec });
        }
    }
    out
}

/// The containers of a pod, init and ephemeral ones included, with whether each is a
/// regular container.
fn containers(pod: Pod<'_>) -> Vec<(Node<'_>, bool)> {
    let mut out = Vec::new();
    for (key, regular) in [("containers", true), ("initContainers", false), ("ephemeralContainers", false)] {
        if let Some(list) = pod.spec.get(key) {
            out.extend(list.items().filter(|c| c.is_mapping()).map(|c| (c, regular)));
        }
    }
    out
}

fn name_of(container: Node<'_>) -> String {
    container.get("name").and_then(Node::scalar).unwrap_or_else(|| "a container".to_owned())
}

/// Where to report about a key of a mapping: the key's entry, or the mapping.
fn at<'a>(node: Node<'a>, key: &str) -> SyntaxNode<'a> {
    node.entry(key).map_or(node.syntax(), |e| e.node)
}

/// The value of a setting of a container's security context, or of the pod's when the
/// container has none.
fn security<'a>(pod: Pod<'a>, container: Node<'a>, key: &str) -> Option<Node<'a>> {
    container.path(&["securityContext", key]).or_else(|| pod.spec.path(&["securityContext", key]))
}

/// Reports, for every container of every pod, what `finding` returns.
fn each_container(
    cx: &mut Context<'_>,
    finding: impl for<'b> Fn(Pod<'b>, Node<'b>, bool) -> Option<(SyntaxNode<'b>, String)>,
) {
    let mut found = Vec::new();
    for pod in pods(cx) {
        for (container, regular) in containers(pod) {
            if let Some((node, message)) = finding(pod, container, regular) {
                found.push((node.id(), message));
            }
        }
    }
    for (id, message) in found {
        let node = cx.tree().node(id);
        cx.report(node, message).emit();
    }
}

fn each_pod(cx: &mut Context<'_>, finding: impl for<'b> Fn(Pod<'b>) -> Option<(SyntaxNode<'b>, String)>) {
    let found: Vec<_> =
        pods(cx).into_iter().filter_map(|pod| finding(pod).map(|(n, m)| (n.id(), m))).collect();
    for (id, message) in found {
        let node = cx.tree().node(id);
        cx.report(node, message).emit();
    }
}

rule!(
    PrivilegedContainer,
    "kubernetes:privileged-container",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-250"],
    "A container runs privileged, with all the devices and capabilities of the node",
    |cx| each_container(cx, |_, c, _| {
        let value = c.path(&["securityContext", "privileged"])?;
        value.is_true().then(|| {
            (value.syntax(), format!("`{}` is privileged: escaping it means owning the node", name_of(c)))
        })
    })
);

rule!(
    PrivilegeEscalationAllowed,
    "kubernetes:privilege-escalation-allowed",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-269"],
    "A container allows its processes to gain more privileges than their parent",
    |cx| each_container(cx, |_, c, _| {
        let value = c.path(&["securityContext", "allowPrivilegeEscalation"])?;
        value
            .is_true()
            .then(|| (value.syntax(), format!("`{}` lets setuid programs gain privileges", name_of(c))))
    })
);

rule!(
    PrivilegeEscalationNotBlocked,
    "kubernetes:privilege-escalation-not-blocked",
    Tier::Strict,
    Level::Note,
    &["security", "cwe-269"],
    "A container does not set `allowPrivilegeEscalation: false`",
    |cx| each_container(cx, |_, c, _| {
        let set = c.path(&["securityContext", "allowPrivilegeEscalation"]).is_some();
        (!set).then(|| {
            (at(c, "name"), format!("`{}` does not set `allowPrivilegeEscalation: false`", name_of(c)))
        })
    })
);

fn volumes(pod: Pod<'_>) -> Vec<Node<'_>> {
    pod.spec.get("volumes").map(|v| v.items().filter(|i| i.is_mapping()).collect()).unwrap_or_default()
}

rule!(
    HostPathVolume,
    "kubernetes:host-path-volume",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "A pod mounts a directory of the node through a hostPath volume",
    |cx| {
        let mut found = Vec::new();
        for pod in pods(cx) {
            for volume in volumes(pod) {
                if let Some(host) = volume.get("hostPath") {
                    let path = host.get("path").and_then(Node::scalar).unwrap_or_default();
                    found.push((at(volume, "hostPath").id(), path));
                }
            }
        }
        for (id, path) in found {
            let node = cx.tree().node(id);
            cx.report(
                node,
                format!(
                    "the pod mounts `{path}` of the node, which ties it to the node and exposes its files"
                ),
            )
            .emit();
        }
    }
);

const SOCKETS: &[&str] = &[
    "/var/run/docker.sock",
    "/run/docker.sock",
    "/run/containerd/containerd.sock",
    "/var/run/containerd/containerd.sock",
    "/var/run/crio/crio.sock",
    "/run/crio/crio.sock",
];

rule!(
    RuntimeSocketMounted,
    "kubernetes:container-runtime-socket",
    Tier::Recommended,
    Level::Error,
    &["security", "cwe-250"],
    "A pod mounts the socket of the container runtime, which controls every container of the node",
    |cx| {
        let mut found = Vec::new();
        for pod in pods(cx) {
            for volume in volumes(pod) {
                let path = volume.path(&["hostPath", "path"]).and_then(Node::scalar).unwrap_or_default();
                if SOCKETS.contains(&path.trim_end_matches('/')) {
                    found.push((at(volume, "hostPath").id(), path));
                }
            }
        }
        for (id, path) in found {
            let node = cx.tree().node(id);
            cx.report(node, format!("`{path}` gives the pod control of every container on the node")).emit();
        }
    }
);

fn pod_flag(cx: &mut Context<'_>, key: &'static str, what: &'static str) {
    each_pod(cx, |pod| {
        let value = pod.spec.get(key)?;
        value.is_true().then(|| (at(pod.spec, key), format!("the pod uses {what} of the node")))
    });
}

rule!(
    HostNetwork,
    "kubernetes:host-network",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "A pod shares the network namespace of its node",
    |cx| pod_flag(cx, "hostNetwork", "the network namespace")
);

rule!(
    HostPid,
    "kubernetes:host-pid",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "A pod shares the process namespace of its node and sees all its processes",
    |cx| pod_flag(cx, "hostPID", "the process namespace")
);

rule!(
    HostIpc,
    "kubernetes:host-ipc",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "A pod shares the IPC namespace of its node",
    |cx| pod_flag(cx, "hostIPC", "the IPC namespace")
);

rule!(
    HostPort,
    "kubernetes:host-port",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "A container binds a port of the node itself",
    |cx| each_container(cx, |_, c, _| {
        let port = c.get("ports")?.items().find_map(|p| p.get("hostPort"))?;
        let number = port.scalar().unwrap_or_default();
        (number != "0").then(|| (port.syntax(), format!("`{}` takes port {number} of the node", name_of(c))))
    })
);

const DANGEROUS_CAPABILITIES: &[&str] = &[
    "ALL",
    "SYS_ADMIN",
    "NET_ADMIN",
    "SYS_PTRACE",
    "SYS_MODULE",
    "DAC_READ_SEARCH",
    "BPF",
    "SYS_RAWIO",
    "SYS_BOOT",
    "PERFMON",
    "SYS_TIME",
];

rule!(
    DangerousCapability,
    "kubernetes:dangerous-capability",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-250"],
    "A container adds a Linux capability that lets it act on the node, such as SYS_ADMIN or NET_ADMIN",
    |cx| each_container(cx, |_, c, _| {
        let added = c.path(&["securityContext", "capabilities", "add"])?;
        let capability = added
            .strings()
            .into_iter()
            .find(|cap| DANGEROUS_CAPABILITIES.contains(&cap.trim_start_matches("CAP_")))?;
        Some((added.syntax(), format!("`{}` adds `{capability}`", name_of(c))))
    })
);

rule!(
    CapabilitiesNotDropped,
    "kubernetes:capabilities-not-dropped",
    Tier::Strict,
    Level::Note,
    &["security"],
    "A container keeps the default Linux capabilities instead of dropping ALL",
    |cx| each_container(cx, |_, c, _| {
        let dropped = c
            .path(&["securityContext", "capabilities", "drop"])
            .is_some_and(|d| d.strings().iter().any(|s| s == "ALL"));
        (!dropped).then(|| (at(c, "name"), format!("`{}` does not drop ALL capabilities", name_of(c))))
    })
);

rule!(
    RunsAsRoot,
    "kubernetes:runs-as-root",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-250"],
    "A container is set to run as root, by `runAsUser: 0` or `runAsNonRoot: false`",
    |cx| each_container(cx, |pod, c, _| {
        if let Some(user) = security(pod, c, "runAsUser").filter(|u| u.is("0")) {
            return Some((user.syntax(), format!("`{}` runs as user 0, root", name_of(c))));
        }
        let non_root = security(pod, c, "runAsNonRoot").filter(|v| v.is_false())?;
        Some((non_root.syntax(), format!("`{}` is allowed to run as root", name_of(c))))
    })
);

rule!(
    RunAsNonRootUnset,
    "kubernetes:run-as-non-root-unset",
    Tier::Strict,
    Level::Note,
    &["security"],
    "Neither a container nor its pod requires a non-root user",
    |cx| each_container(cx, |pod, c, _| {
        let required = security(pod, c, "runAsNonRoot").is_some_and(super::super::syntax::Node::is_true)
            || security(pod, c, "runAsUser").and_then(Node::scalar).is_some_and(|u| u != "0");
        (!required)
            .then(|| (at(c, "name"), format!("`{}` may run as root: set `runAsNonRoot: true`", name_of(c))))
    })
);

rule!(
    WritableRootFilesystem,
    "kubernetes:writable-root-filesystem",
    Tier::Strict,
    Level::Note,
    &["security"],
    "A container can write to its root filesystem",
    |cx| each_container(cx, |_, c, _| {
        let read_only = c
            .path(&["securityContext", "readOnlyRootFilesystem"])
            .is_some_and(super::super::syntax::Node::is_true);
        (!read_only).then(|| {
            (
                at(c, "name"),
                format!("`{}` can change its own files: set `readOnlyRootFilesystem: true`", name_of(c)),
            )
        })
    })
);

rule!(
    MissingResourceLimits,
    "kubernetes:missing-resource-limits",
    Tier::Strict,
    Level::Note,
    &["performance"],
    "A container sets no memory limit, so it can take the memory of its node",
    |cx| each_container(cx, |_, c, regular| {
        let limited = c.path(&["resources", "limits", "memory"]).is_some();
        (regular && !limited).then(|| (at(c, "name"), format!("`{}` has no memory limit", name_of(c))))
    })
);

rule!(
    MissingResourceRequests,
    "kubernetes:missing-resource-requests",
    Tier::Strict,
    Level::Note,
    &["performance"],
    "A container requests no CPU or memory, so the scheduler places it blindly",
    |cx| each_container(cx, |_, c, regular| {
        let requests =
            c.path(&["resources", "requests"]).is_some() || c.path(&["resources", "limits"]).is_some();
        (regular && !requests).then(|| (at(c, "name"), format!("`{}` requests no resources", name_of(c))))
    })
);

/// Whether an image reference moves: the `latest` tag, or no tag and no digest.
fn floating(image: &str) -> bool {
    if image.contains('@') || image.contains('$') || image.contains("{{") || image.is_empty() {
        return false;
    }
    let last = image.rsplit('/').next().unwrap_or(image);
    match last.rsplit_once(':') {
        Some((_, tag)) => tag == "latest",
        None => true,
    }
}

rule!(
    ImageLatestTag,
    "kubernetes:image-latest-tag",
    Tier::Recommended,
    Level::Warning,
    &["maintainability"],
    "A container image is named by the `latest` tag or by no tag, so each pull may run other code",
    |cx| each_container(cx, |_, c, _| {
        let image = c.get("image")?;
        let name = image.scalar()?;
        floating(&name).then(|| (image.syntax(), format!("`{name}` may be a different image at each pull")))
    })
);

rule!(
    SecretInEnv,
    "kubernetes:secret-in-env",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-798"],
    "An environment variable with a credential's name has its value written into the manifest",
    |cx| each_container(cx, |_, c, _| {
        c.get("env")?.items().find_map(|var| {
            let name = var.get("name")?.scalar()?;
            let value = var.get("value")?;
            let text = value.scalar()?;
            (secret_name(&name) && literal_secret(&text)).then(|| {
                (
                    value.syntax(),
                    format!(
                        "`{name}` holds a credential in plain text; take it from a Secret with `valueFrom`"
                    ),
                )
            })
        })
    })
);

rule!(
    TokenAutomounted,
    "kubernetes:service-account-token-mounted",
    Tier::Strict,
    Level::Note,
    &["security"],
    "A pod gets its service account token mounted without saying it needs it",
    |cx| each_pod(cx, |pod| {
        let set = pod.spec.get("automountServiceAccountToken").is_some();
        (!set).then(|| (at(pod.object, "kind"), "the pod gets an API token mounted: set `automountServiceAccountToken: false` unless it calls the API".to_owned()))
    })
);

rule!(
    DefaultNamespace,
    "kubernetes:default-namespace",
    Tier::Strict,
    Level::Note,
    &["maintainability"],
    "An object is placed in the `default` namespace",
    |cx| {
        let found: Vec<_> = objects(cx)
            .into_iter()
            .filter_map(|o| {
                o.path(&["metadata", "namespace"]).filter(|n| n.is("default")).map(|n| n.syntax().id())
            })
            .collect();
        for id in found {
            let node = cx.tree().node(id);
            cx.report(
                node,
                "objects in `default` share it with everything else deployed without a namespace",
            )
            .emit();
        }
    }
);

rule!(
    NodePortService,
    "kubernetes:node-port-service",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "A Service of type NodePort opens a port on every node of the cluster",
    |cx| {
        let found: Vec<_> = objects(cx)
            .into_iter()
            .filter(|o| kind_of(*o) == "Service")
            .filter_map(|o| o.path(&["spec", "type"]).filter(|t| t.is("NodePort")).map(|t| t.syntax().id()))
            .collect();
        for id in found {
            let node = cx.tree().node(id);
            cx.report(node, "the service is reachable on a port of every node, past any ingress").emit();
        }
    }
);

rule!(
    SeccompUnconfined,
    "kubernetes:seccomp-unconfined",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "A pod or container runs without a seccomp profile",
    |cx| each_container(cx, |pod, c, _| {
        let kind = security(pod, c, "seccompProfile").and_then(|p| p.get("type"))?;
        kind.is("Unconfined").then(|| (kind.syntax(), format!("`{}` may make any system call", name_of(c))))
    })
);

rule!(
    AppArmorUnconfined,
    "kubernetes:apparmor-unconfined",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "A pod or container runs without an AppArmor profile",
    |cx| {
        let mut found = Vec::new();
        for pod in pods(cx) {
            for (container, _) in containers(pod) {
                if let Some(kind) = security(pod, container, "appArmorProfile")
                    .and_then(|p| p.get("type"))
                    .filter(|t| t.is("Unconfined"))
                {
                    found.push(kind.syntax().id());
                }
            }
            let annotations = pod
                .object
                .path(&["spec", "template", "metadata", "annotations"])
                .or_else(|| pod.object.path(&["metadata", "annotations"]));
            for entry in annotations.into_iter().flat_map(Node::entries) {
                if entry.key.starts_with("container.apparmor.security.beta.kubernetes.io/")
                    && entry.value.is_some_and(|v| v.is("unconfined"))
                {
                    found.push(entry.node.id());
                }
            }
        }
        for id in found {
            let node = cx.tree().node(id);
            cx.report(node, "AppArmor does not confine this container").emit();
        }
    }
);

rule!(
    ProcMountUnmasked,
    "kubernetes:proc-mount-unmasked",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "A container sees /proc of the node unmasked",
    |cx| each_container(cx, |_, c, _| {
        let mount = c.path(&["securityContext", "procMount"])?;
        mount.is("Unmasked").then(|| {
            (mount.syntax(), format!("`{}` sees the parts of /proc that are masked by default", name_of(c)))
        })
    })
);

const SAFE_SYSCTLS: &[&str] = &[
    "kernel.shm_rmid_forced",
    "net.ipv4.ip_local_port_range",
    "net.ipv4.ip_unprivileged_port_start",
    "net.ipv4.tcp_syncookies",
    "net.ipv4.ping_group_range",
    "net.ipv4.ip_local_reserved_ports",
    "net.ipv4.tcp_keepalive_time",
    "net.ipv4.tcp_fin_timeout",
    "net.ipv4.tcp_keepalive_intvl",
    "net.ipv4.tcp_keepalive_probes",
];

rule!(
    UnsafeSysctl,
    "kubernetes:unsafe-sysctl",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "A pod sets a sysctl outside the safe set, which can affect other pods of the node",
    |cx| each_pod(cx, |pod| {
        let sysctls = pod.spec.path(&["securityContext", "sysctls"])?;
        sysctls.items().find_map(|s| {
            let name = s.get("name")?.scalar()?;
            (!SAFE_SYSCTLS.contains(&name.as_str()))
                .then(|| (s.syntax(), format!("`{name}` is not a namespaced, safe sysctl")))
        })
    })
);

rule!(
    SharedProcessNamespace,
    "kubernetes:shared-process-namespace",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "The containers of a pod share one process namespace and can see and signal each other",
    |cx| each_pod(cx, |pod| {
        let value = pod.spec.get("shareProcessNamespace")?;
        value.is_true().then(|| {
            (
                at(pod.spec, "shareProcessNamespace"),
                "every container of the pod sees the processes and files of the others".to_owned(),
            )
        })
    })
);

rule!(
    HostProcessContainer,
    "kubernetes:host-process-container",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-250"],
    "A Windows container runs as a process of the host",
    |cx| each_container(cx, |pod, c, _| {
        let value = security(pod, c, "windowsOptions").and_then(|w| w.get("hostProcess"))?;
        value
            .is_true()
            .then(|| (value.syntax(), format!("`{}` runs directly on the Windows node", name_of(c))))
    })
);

fn rbac_rules<'a>(cx: &Context<'a>) -> Vec<Node<'a>> {
    objects(cx)
        .into_iter()
        .filter(|o| matches!(kind_of(*o).as_str(), "Role" | "ClusterRole"))
        .flat_map(|o| o.get("rules").into_iter().flat_map(Node::items).collect::<Vec<_>>())
        .collect()
}

fn report_rules(cx: &mut Context<'_>, finding: impl for<'b> Fn(Node<'b>) -> Option<String>) {
    let found: Vec<_> =
        rbac_rules(cx).into_iter().filter_map(|r| finding(r).map(|m| (r.syntax().id(), m))).collect();
    for (id, message) in found {
        let node = cx.tree().node(id);
        cx.report(node, message).emit();
    }
}

fn list(rule: Node<'_>, key: &str) -> Vec<String> {
    rule.get(key).map(Node::strings).unwrap_or_default()
}

rule!(
    RbacWildcard,
    "kubernetes:rbac-wildcard",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-269"],
    "An RBAC rule grants every verb or every resource with `*`",
    |cx| report_rules(cx, |rule| {
        let verbs = list(rule, "verbs").contains(&"*".to_owned());
        let resources = list(rule, "resources").contains(&"*".to_owned());
        (verbs || resources).then(|| {
            format!(
                "the rule grants {} with `*`, including what is added later",
                if verbs { "every verb" } else { "every resource" }
            )
        })
    })
);

rule!(
    RbacReadsSecrets,
    "kubernetes:rbac-reads-secrets",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "An RBAC rule lets its subjects read Secrets",
    |cx| report_rules(cx, |rule| {
        let secrets = list(rule, "resources").iter().any(|r| r == "secrets");
        let reads = list(rule, "verbs").iter().any(|v| matches!(v.as_str(), "get" | "list" | "watch" | "*"));
        let named = rule.get("resourceNames").is_some();
        (secrets && reads && !named)
            .then(|| "the rule lets its subjects read every Secret in scope".to_owned())
    })
);

rule!(
    RbacEscalation,
    "kubernetes:rbac-escalation",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-269"],
    "An RBAC rule grants `escalate`, `bind` or `impersonate`, which let its subjects gain more rights",
    |cx| report_rules(cx, |rule| {
        let verb = list(rule, "verbs")
            .into_iter()
            .find(|v| matches!(v.as_str(), "escalate" | "bind" | "impersonate"))?;
        Some(format!("`{verb}` lets the subjects of this role give themselves more rights"))
    })
);

rule!(
    ClusterAdminBinding,
    "kubernetes:cluster-admin-binding",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-269"],
    "A binding grants the cluster-admin role",
    |cx| {
        let found: Vec<_> = objects(cx)
            .into_iter()
            .filter(|o| matches!(kind_of(*o).as_str(), "ClusterRoleBinding" | "RoleBinding"))
            .filter_map(|o| {
                o.path(&["roleRef", "name"]).filter(|n| n.is("cluster-admin")).map(|n| n.syntax().id())
            })
            .collect();
        for id in found {
            let node = cx.tree().node(id);
            cx.report(node, "the subjects get every right on the cluster").emit();
        }
    }
);

fn probe_rule(cx: &mut Context<'_>, key: &'static str, what: &'static str) {
    each_container(cx, |pod, c, regular| {
        let long_running = pod.kind == "workload" && !matches!(kind_of(pod.object).as_str(), "Job");
        (long_running && regular && c.get(key).is_none())
            .then(|| (at(c, "name"), format!("`{}` has no {what}", name_of(c))))
    });
}

rule!(
    MissingLivenessProbe,
    "kubernetes:missing-liveness-probe",
    Tier::Strict,
    Level::Note,
    &["maintainability"],
    "A long-running container has no liveness probe, so a hung process is never restarted",
    |cx| probe_rule(cx, "livenessProbe", "liveness probe")
);

rule!(
    MissingReadinessProbe,
    "kubernetes:missing-readiness-probe",
    Tier::Strict,
    Level::Note,
    &["maintainability"],
    "A long-running container has no readiness probe, so it gets traffic before it is ready",
    |cx| probe_rule(cx, "readinessProbe", "readiness probe")
);

rule!(
    IngressWithoutTls,
    "kubernetes:ingress-without-tls",
    Tier::Strict,
    Level::Note,
    &["security", "cwe-319"],
    "An Ingress serves its hosts without TLS",
    |cx| {
        let found: Vec<_> = objects(cx)
            .into_iter()
            .filter(|o| {
                kind_of(*o) == "Ingress"
                    && o.path(&["spec", "tls"]).is_none()
                    && o.path(&["spec", "rules"]).is_some()
            })
            .map(|o| at(o, "kind").id())
            .collect();
        for id in found {
            let node = cx.tree().node(id);
            cx.report(node, "the ingress has no `tls` section, so its hosts are served over plain HTTP")
                .emit();
        }
    }
);

rule!(
    DuplicateEnvName,
    "kubernetes:duplicate-env-name",
    Tier::Default,
    Level::Error,
    &["bug"],
    "A container defines the same environment variable twice, and the later value wins",
    |cx| {
        let mut found = Vec::new();
        for pod in pods(cx) {
            for (container, _) in containers(pod) {
                let mut seen = BTreeSet::new();
                for var in container.get("env").into_iter().flat_map(Node::items) {
                    let Some(name) = var.get("name").and_then(Node::scalar) else { continue };
                    if !seen.insert(name.clone()) {
                        found.push((var.syntax().id(), name, name_of(container)));
                    }
                }
            }
        }
        for (id, name, container) in found {
            let node = cx.tree().node(id);
            cx.report(node, format!("`{name}` is set twice in `{container}`; the first value is ignored"))
                .emit();
        }
    }
);

rule!(
    DuplicateContainerName,
    "kubernetes:duplicate-container-name",
    Tier::Default,
    Level::Error,
    &["bug"],
    "Two containers of a pod have the same name, which the API server rejects",
    |cx| {
        let mut found = Vec::new();
        for pod in pods(cx) {
            let mut seen = BTreeSet::new();
            for (container, _) in containers(pod) {
                let Some(name) = container.get("name").and_then(Node::scalar) else { continue };
                if !seen.insert(name.clone()) {
                    found.push((at(container, "name").id(), name));
                }
            }
        }
        for (id, name) in found {
            let node = cx.tree().node(id);
            cx.report(node, format!("another container of the pod is named `{name}`")).emit();
        }
    }
);

rule!(
    DuplicateContainerPort,
    "kubernetes:duplicate-container-port",
    Tier::Default,
    Level::Error,
    &["bug"],
    "A container lists the same port and protocol twice",
    |cx| each_container(cx, |_, c, _| {
        let mut seen = BTreeSet::new();
        c.get("ports")?.items().find_map(|port| {
            let number = port.get("containerPort")?.scalar()?;
            let protocol = port.get("protocol").and_then(Node::scalar).unwrap_or_else(|| "TCP".to_owned());
            (!seen.insert((number.clone(), protocol.clone()))).then(|| {
                (port.syntax(), format!("port {number}/{protocol} of `{}` is listed twice", name_of(c)))
            })
        })
    })
);

rule!(
    SelectorMismatch,
    "kubernetes:selector-mismatch",
    Tier::Default,
    Level::Error,
    &["bug"],
    "The selector of a workload does not match the labels of its pod template",
    |cx| {
        let mut found = Vec::new();
        for object in objects(cx) {
            if !matches!(kind_of(object).as_str(), "Deployment" | "StatefulSet" | "DaemonSet" | "ReplicaSet")
            {
                continue;
            }
            let Some(selector) = object.path(&["spec", "selector", "matchLabels"]) else { continue };
            let Some(labels) = object.path(&["spec", "template", "metadata", "labels"]) else { continue };
            if !selector.is_mapping() || !labels.is_mapping() {
                continue;
            }
            for entry in selector.entries() {
                let wanted = entry.value.and_then(Node::scalar).unwrap_or_default();
                let actual = labels.get(&entry.key).and_then(Node::scalar);
                if actual.as_deref() != Some(wanted.as_str()) {
                    found.push((entry.node.id(), entry.key.clone(), wanted));
                }
            }
        }
        for (id, key, wanted) in found {
            let node = cx.tree().node(id);
            cx.report(node, format!("the pod template has no label `{key}: {wanted}`, so the workload selects none of its pods")).emit();
        }
    }
);

fn invalid_port(node: Node<'_>) -> Option<String> {
    let text = node.scalar()?;
    let number: i64 = text.parse().ok()?;
    (!(1..=65535).contains(&number)).then_some(text)
}

rule!(
    InvalidPort,
    "kubernetes:invalid-port",
    Tier::Default,
    Level::Error,
    &["bug"],
    "A port number is outside 1 to 65535",
    |cx| each_container(cx, |_, c, _| {
        c.get("ports")?.items().find_map(|port| {
            ["containerPort", "hostPort"].iter().find_map(|key| {
                let value = port.get(key)?;
                let text = invalid_port(value)?;
                (!(*key == "hostPort" && text == "0"))
                    .then(|| (value.syntax(), format!("`{text}` is not a valid port")))
            })
        })
    })
);

/// API versions the API server no longer serves, by group and version, with the kinds they
/// held (`*` for all) and the release that removed them.
const REMOVED: &[(&str, &str, &str)] = &[
    ("extensions/v1beta1", "*", "1.22"),
    ("apps/v1beta1", "*", "1.16"),
    ("apps/v1beta2", "*", "1.16"),
    ("policy/v1beta1", "*", "1.25"),
    ("batch/v1beta1", "CronJob", "1.25"),
    ("networking.k8s.io/v1beta1", "*", "1.22"),
    ("rbac.authorization.k8s.io/v1beta1", "*", "1.22"),
    ("rbac.authorization.k8s.io/v1alpha1", "*", "1.22"),
    ("apiextensions.k8s.io/v1beta1", "*", "1.22"),
    ("admissionregistration.k8s.io/v1beta1", "*", "1.22"),
    ("certificates.k8s.io/v1beta1", "*", "1.22"),
    ("coordination.k8s.io/v1beta1", "*", "1.22"),
    ("apiregistration.k8s.io/v1beta1", "*", "1.22"),
    ("authentication.k8s.io/v1beta1", "*", "1.22"),
    ("authorization.k8s.io/v1beta1", "*", "1.22"),
    ("storage.k8s.io/v1beta1", "CSIDriver", "1.22"),
    ("storage.k8s.io/v1beta1", "CSINode", "1.22"),
    ("storage.k8s.io/v1beta1", "StorageClass", "1.22"),
    ("storage.k8s.io/v1beta1", "VolumeAttachment", "1.22"),
    ("storage.k8s.io/v1beta1", "CSIStorageCapacity", "1.27"),
    ("autoscaling/v2beta1", "*", "1.25"),
    ("autoscaling/v2beta2", "*", "1.26"),
    ("discovery.k8s.io/v1beta1", "*", "1.25"),
    ("events.k8s.io/v1beta1", "*", "1.25"),
    ("node.k8s.io/v1beta1", "*", "1.25"),
    ("flowcontrol.apiserver.k8s.io/v1beta1", "*", "1.26"),
    ("flowcontrol.apiserver.k8s.io/v1beta2", "*", "1.29"),
];

rule!(
    RemovedApiVersion,
    "kubernetes:removed-api-version",
    Tier::Default,
    Level::Error,
    &["bug"],
    "An object uses an API version that current Kubernetes releases no longer serve",
    |cx| {
        let mut found = Vec::new();
        for object in objects(cx) {
            let Some(version) = object.get("apiVersion") else { continue };
            let Some(text) = version.scalar() else { continue };
            let kind = kind_of(object);
            if let Some((_, _, release)) =
                REMOVED.iter().find(|(v, k, _)| *v == text && (*k == "*" || *k == kind))
            {
                found.push((version.syntax().id(), text, kind, *release));
            }
        }
        for (id, version, kind, release) in found {
            let node = cx.tree().node(id);
            cx.report(
                node,
                format!("`{version}` {kind} was removed in Kubernetes {release}; the API server rejects it"),
            )
            .emit();
        }
    }
);

rule!(
    UnknownVolumeMount,
    "kubernetes:unknown-volume-mount",
    Tier::Default,
    Level::Error,
    &["bug"],
    "A container mounts a volume that its pod does not define",
    |cx| each_container(cx, |pod, c, _| {
        let mut defined: BTreeSet<String> =
            volumes(pod).into_iter().filter_map(|v| v.get("name").and_then(Node::scalar)).collect();
        // A StatefulSet mounts the claims of its templates by their names.
        defined.extend(
            pod.object
                .path(&["spec", "volumeClaimTemplates"])
                .into_iter()
                .flat_map(Node::items)
                .filter_map(|t| t.path(&["metadata", "name"]).and_then(Node::scalar)),
        );
        if pod.spec.get("volumes").is_some_and(|v| !v.is_sequence()) {
            return None;
        }
        c.get("volumeMounts")?.items().find_map(|mount| {
            let name = mount.get("name")?.scalar()?;
            (!defined.contains(&name)).then(|| {
                (
                    mount.syntax(),
                    format!("`{}` mounts `{name}`, which is not a volume of the pod", name_of(c)),
                )
            })
        })
    })
);
