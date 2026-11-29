//! Compose files. The security rules are the Compose counterparts of the Kubernetes ones:
//! privileged services, the host's namespaces and runtime socket, added capabilities and
//! disabled security profiles (Compose specification; Docker's documentation on runtime
//! privileges); the bug rules follow the specification: host ports that two services
//! cannot both bind, and dependencies on services that do not exist.

use std::collections::BTreeMap;

use tx0_config::{Level, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::NodeId;

use super::{documents, literal_secret, rule, secret_name};
use crate::syntax::{Kind, Node};

pub(super) fn all() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(Privileged::new()),
        Box::new(HostNetwork::new()),
        Box::new(HostPid::new()),
        Box::new(HostIpc::new()),
        Box::new(HostUserNamespace::new()),
        Box::new(RuntimeSocket::new()),
        Box::new(SensitiveHostMount::new()),
        Box::new(DangerousCapability::new()),
        Box::new(ImageLatest::new()),
        Box::new(SecretInEnvironment::new()),
        Box::new(SecurityProfileDisabled::new()),
        Box::new(DatabasePortPublished::new()),
        Box::new(DuplicateHostPort::new()),
        Box::new(UnknownDependency::new()),
        Box::new(ObsoleteVersion::new()),
    ]
}

/// The services of the Compose files of a file, as (name, service, file).
fn services<'a>(cx: &Context<'a>) -> Vec<(String, Node<'a>, Node<'a>)> {
    let mut out = Vec::new();
    for file in documents(cx, Kind::Compose) {
        for entry in file.get("services").into_iter().flat_map(Node::entries) {
            if let Some(service) = entry.value.filter(|s| s.is_mapping()) {
                out.push((entry.key.clone(), service, file));
            }
        }
    }
    out
}

fn report_all(cx: &mut Context<'_>, found: Vec<(NodeId, String)>) {
    for (id, message) in found {
        let node = cx.tree().node(id);
        cx.report(node, message).emit();
    }
}

fn each_service(cx: &mut Context<'_>, finding: impl for<'b> Fn(&str, Node<'b>) -> Option<(NodeId, String)>) {
    let found = services(cx).into_iter().filter_map(|(name, service, _)| finding(&name, service)).collect();
    report_all(cx, found);
}

fn setting(cx: &mut Context<'_>, key: &'static str, value: &'static str, what: &'static str) {
    each_service(cx, |name, service| {
        let v = service.get(key).filter(|v| v.is(value))?;
        Some((v.syntax().id(), format!("service `{name}` uses {what} of the host")))
    });
}

rule!(
    Privileged,
    "compose:privileged-service",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-250"],
    "A service runs privileged, with all devices and capabilities of the host",
    |cx| each_service(cx, |name, service| {
        let v = service.get("privileged").filter(|v| v.is_true())?;
        Some((v.syntax().id(), format!("service `{name}` is privileged: escaping it means owning the host")))
    })
);

rule!(
    HostNetwork,
    "compose:host-network",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "A service shares the network namespace of the host",
    |cx| setting(cx, "network_mode", "host", "the network namespace")
);

rule!(
    HostPid,
    "compose:host-pid",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "A service shares the process namespace of the host",
    |cx| setting(cx, "pid", "host", "the process namespace")
);

rule!(
    HostIpc,
    "compose:host-ipc",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "A service shares the IPC namespace of the host",
    |cx| setting(cx, "ipc", "host", "the IPC namespace")
);

rule!(
    HostUserNamespace,
    "compose:host-user-namespace",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "A service turns off user namespace remapping",
    |cx| setting(cx, "userns_mode", "host", "the user namespace")
);

/// The host paths a service mounts, from short and long volume syntax.
fn host_paths(service: Node<'_>) -> Vec<(Node<'_>, String)> {
    let mut out = Vec::new();
    for volume in service.get("volumes").into_iter().flat_map(Node::items) {
        let source = if volume.is_mapping() {
            volume.get("source").and_then(Node::scalar)
        } else {
            volume.scalar().map(|s| s.split(':').next().unwrap_or("").to_owned())
        };
        if let Some(source) = source.filter(|s| s.starts_with('/')) {
            out.push((volume, source));
        }
    }
    out
}

const SOCKETS: &[&str] = &[
    "/var/run/docker.sock",
    "/run/docker.sock",
    "/run/containerd/containerd.sock",
    "/var/run/containerd/containerd.sock",
    "/run/podman/podman.sock",
];

rule!(
    RuntimeSocket,
    "compose:container-runtime-socket",
    Tier::Recommended,
    Level::Error,
    &["security", "cwe-250"],
    "A service mounts the socket of the container runtime, which controls every container of the host",
    |cx| each_service(cx, |name, service| {
        let (volume, path) = host_paths(service).into_iter().find(|(_, p)| SOCKETS.contains(&p.as_str()))?;
        Some((volume.syntax().id(), format!("`{path}` gives service `{name}` control of the host")))
    })
);

const SENSITIVE: &[&str] =
    &["/", "/etc", "/root", "/proc", "/sys", "/dev", "/boot", "/var/run", "/run", "/var/lib/docker"];

rule!(
    SensitiveHostMount,
    "compose:sensitive-host-mount",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "A service mounts a system directory of the host, such as `/`, `/etc` or `/proc`",
    |cx| each_service(cx, |name, service| {
        let (volume, path) = host_paths(service)
            .into_iter()
            .find(|(_, p)| SENSITIVE.contains(&p.trim_end_matches('/').max("/")))?;
        Some((volume.syntax().id(), format!("service `{name}` mounts `{path}` of the host")))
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
];

rule!(
    DangerousCapability,
    "compose:dangerous-capability",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-250"],
    "A service adds a Linux capability that lets it act on the host, such as SYS_ADMIN",
    |cx| each_service(cx, |name, service| {
        let added = service.get("cap_add")?;
        let capability = added
            .strings()
            .into_iter()
            .find(|c| DANGEROUS_CAPABILITIES.contains(&c.trim_start_matches("CAP_")))?;
        Some((added.syntax().id(), format!("service `{name}` adds `{capability}`")))
    })
);

rule!(
    ImageLatest,
    "compose:image-latest-tag",
    Tier::Recommended,
    Level::Warning,
    &["maintainability"],
    "A service runs an image by its `latest` tag or by no tag",
    |cx| each_service(cx, |name, service| {
        let image = service.get("image")?;
        let text = image.scalar()?;
        if text.contains('$') || text.contains('@') || service.get("build").is_some() {
            return None;
        }
        let last = text.rsplit('/').next().unwrap_or(&text);
        let floating = last.rsplit_once(':').is_none_or(|(_, tag)| tag == "latest");
        floating.then(|| {
            (image.syntax().id(), format!("service `{name}` may run a different `{text}` after each pull"))
        })
    })
);

/// The variables of a service's environment, from the mapping and the list syntax.
fn environment(service: Node<'_>) -> Vec<(String, String, NodeId)> {
    let Some(env) = service.get("environment") else { return Vec::new() };
    if env.is_mapping() {
        env.entries().filter_map(|e| Some((e.key.clone(), e.value?.scalar()?, e.node.id()))).collect()
    } else {
        env.items()
            .filter_map(|item| {
                let text = item.scalar()?;
                let (name, value) = text.split_once('=')?;
                Some((name.to_owned(), value.to_owned(), item.syntax().id()))
            })
            .collect()
    }
}

rule!(
    SecretInEnvironment,
    "compose:secret-in-environment",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-798"],
    "A service's environment has a credential written into the Compose file",
    |cx| {
        let found = services(cx)
            .into_iter()
            .flat_map(|(name, service, _)| {
                environment(service)
                    .into_iter()
                    .filter(|(var, value, _)| secret_name(var) && literal_secret(value))
                    .map(move |(var, _, id)| (id, format!("`{var}` of service `{name}` is a credential in plain text; use a secret or an env file")))
                    .collect::<Vec<_>>()
            })
            .collect();
        report_all(cx, found);
    }
);

rule!(
    SecurityProfileDisabled,
    "compose:security-profile-disabled",
    Tier::Recommended,
    Level::Warning,
    &["security"],
    "A service turns off seccomp, AppArmor or SELinux confinement",
    |cx| each_service(cx, |name, service| {
        let options = service.get("security_opt")?;
        let option = options.strings().into_iter().find(|o| {
            let o = o.replace('=', ":");
            o == "seccomp:unconfined" || o == "apparmor:unconfined" || o == "label:disable"
        })?;
        Some((options.syntax().id(), format!("service `{name}` runs with `{option}`")))
    })
);

/// The published ports of a service: host IP, host port, container port, protocol.
fn published(service: Node<'_>) -> Vec<(Option<String>, String, String, String, NodeId)> {
    let mut out = Vec::new();
    for port in service.get("ports").into_iter().flat_map(Node::items) {
        if port.is_mapping() {
            let target = port.get("target").and_then(Node::scalar).unwrap_or_default();
            let Some(host) = port.get("published").and_then(Node::scalar) else { continue };
            let ip = port.get("host_ip").and_then(Node::scalar);
            let protocol = port.get("protocol").and_then(Node::scalar).unwrap_or_else(|| "tcp".to_owned());
            out.push((ip, host, target, protocol, port.syntax().id()));
            continue;
        }
        let Some(text) = port.scalar() else { continue };
        let (text, protocol) = text.split_once('/').map_or((text.as_str(), "tcp"), |(t, p)| (t, p));
        let parts: Vec<&str> = text.rsplitn(3, ':').collect();
        let (ip, host, target) = match parts.as_slice() {
            [target, host, ip] => (Some((*ip).to_owned()), (*host).to_owned(), (*target).to_owned()),
            [target, host] => (None, (*host).to_owned(), (*target).to_owned()),
            _ => continue,
        };
        out.push((ip, host, target, protocol.to_owned(), port.syntax().id()));
    }
    out
}

const DATABASE_PORTS: &[(&str, &str)] = &[
    ("5432", "PostgreSQL"),
    ("3306", "MySQL"),
    ("27017", "MongoDB"),
    ("6379", "Redis"),
    ("9200", "Elasticsearch"),
    ("11211", "Memcached"),
    ("5984", "CouchDB"),
    ("9042", "Cassandra"),
    ("1433", "SQL Server"),
];

rule!(
    DatabasePortPublished,
    "compose:database-port-published",
    Tier::Strict,
    Level::Note,
    &["security"],
    "A service publishes a database port on every interface of the host",
    |cx| each_service(cx, |name, service| {
        let (_, host, _, _, id) = published(service).into_iter().find(|(ip, _, target, _, _)| {
            ip.as_deref().is_none_or(|ip| ip == "0.0.0.0" || ip == "::")
                && DATABASE_PORTS.iter().any(|(p, _)| p == target)
        })?;
        let database = DATABASE_PORTS
            .iter()
            .find(|(p, _)| published(service).iter().any(|(_, _, t, _, _)| t == p))
            .map_or("database", |(_, d)| d);
        Some((
            id,
            format!(
                "service `{name}` publishes its {database} port as {host} on every interface; bind it to 127.0.0.1"
            ),
        ))
    })
);

rule!(
    DuplicateHostPort,
    "compose:duplicate-host-port",
    Tier::Default,
    Level::Error,
    &["bug"],
    "Two services publish the same host port, and the second cannot start",
    |cx| {
        let mut seen: BTreeMap<(String, String, String), String> = BTreeMap::new();
        let mut found = Vec::new();
        for (name, service, _) in services(cx) {
            if service.get("profiles").is_some() {
                continue;
            }
            for (ip, host, _, protocol, id) in published(service) {
                if host.contains('$') || host.contains('-') || host.is_empty() {
                    continue;
                }
                let key = (ip.unwrap_or_default(), host.clone(), protocol);
                match seen.get(&key) {
                    Some(other) if *other != name => {
                        found.push((id, format!("port {host} is published by service `{other}` already")));
                    }
                    _ => {
                        seen.insert(key, name.clone());
                    }
                }
            }
        }
        report_all(cx, found);
    }
);

rule!(
    UnknownDependency,
    "compose:unknown-dependency",
    Tier::Recommended,
    Level::Error,
    &["bug"],
    "A service depends on a service that the file does not define",
    |cx| {
        let mut found = Vec::new();
        for file in documents(cx, Kind::Compose) {
            let Some(all) = file.get("services") else { continue };
            let names: Vec<String> = all.entries().map(|e| e.key).collect();
            for entry in all.entries() {
                let Some(depends) = entry.value.and_then(|s| s.get("depends_on")) else { continue };
                let wanted: Vec<String> = if depends.is_mapping() {
                    depends.entries().map(|e| e.key).collect()
                } else {
                    depends.strings()
                };
                for dependency in wanted {
                    if !names.contains(&dependency) {
                        found.push((
                            depends.syntax().id(),
                            format!(
                                "service `{}` depends on `{dependency}`, which is not defined here",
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
    ObsoleteVersion,
    "compose:obsolete-version",
    Tier::Strict,
    Level::Note,
    &["maintainability"],
    "A Compose file has a top-level `version`, which current Compose ignores",
    |cx| {
        let found = documents(cx, Kind::Compose)
            .into_iter()
            .filter_map(|file| {
                file.entry("version").map(|e| (e.node.id(), "`version` is obsolete and ignored".to_owned()))
            })
            .collect();
        report_all(cx, found);
    }
);
