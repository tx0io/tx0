//! Network rules open to the whole internet: security groups of AWS, firewall rules of
//! Google Cloud and network security groups of Azure that let any address reach
//! administration and database ports, or every port (CWE-284). And database firewall rules
//! of Azure that allow every IPv4 address.

use tx0_config::{Level, Tier};
use tx0_rule::Context;
use tx0_syntax::NodeId;

use super::{report_all, resources, rule};
use crate::syntax::{Block, Value};

pub(super) fn all() -> Vec<Box<dyn tx0_rule::Rule>> {
    vec![
        Box::new(AwsOpenAdminPort::new()),
        Box::new(AwsOpenAllPorts::new()),
        Box::new(GcpOpenAdminPort::new()),
        Box::new(GcpOpenAllPorts::new()),
        Box::new(AzureOpenAdminPort::new()),
        Box::new(AzureOpenAllPorts::new()),
        Box::new(AzureDatabaseFirewallOpen::new()),
    ]
}

/// Ports that serve administration or data and have no business being open to everyone.
const ADMIN_PORTS: &[(u32, &str)] = &[
    (22, "SSH"),
    (3389, "RDP"),
    (23, "Telnet"),
    (21, "FTP"),
    (5900, "VNC"),
    (445, "SMB"),
    (135, "RPC"),
    (3306, "MySQL"),
    (5432, "PostgreSQL"),
    (1433, "SQL Server"),
    (1521, "Oracle"),
    (27017, "MongoDB"),
    (6379, "Redis"),
    (9200, "Elasticsearch"),
    (5601, "Kibana"),
    (11211, "Memcached"),
    (9042, "Cassandra"),
    (2375, "Docker"),
    (2376, "Docker"),
    (2379, "etcd"),
    (10250, "kubelet"),
];

fn open_to_all(cidrs: &[String]) -> bool {
    cidrs
        .iter()
        .any(|c| matches!(c.as_str(), "0.0.0.0/0" | "::/0" | "*" | "0.0.0.0" | "Internet" | "any" | "Any"))
}

/// The admin port in `low..=high`, if any.
fn admin_port(low: u32, high: u32) -> Option<(u32, &'static str)> {
    ADMIN_PORTS.iter().copied().find(|(port, _)| (low..=high).contains(port))
}

/// A rule that opens a range of ports to everyone, with where to report it.
struct Opening {
    at: NodeId,
    what: String,
    low: u32,
    high: u32,
}

fn number(value: &Value) -> Option<u32> {
    value.as_str()?.parse().ok()
}

fn aws_openings(cx: &Context<'_>) -> Vec<Opening> {
    let mut out = Vec::new();
    let mut add = |block: Block<'_>, what: String, cidrs: Vec<String>| {
        if !open_to_all(&cidrs) {
            return;
        }
        let protocol = block
            .value("protocol")
            .as_str()
            .or(block.value("ip_protocol").as_str())
            .map(str::to_owned)
            .unwrap_or_default();
        let (low, high) = if matches!(protocol.as_str(), "-1" | "all") {
            (0, 65535)
        } else {
            match (number(&block.value("from_port")), number(&block.value("to_port"))) {
                (Some(low), Some(high)) => (low, high),
                _ => return,
            }
        };
        out.push(Opening { at: block.syntax().id(), what, low, high });
    };
    for (group, kind, name) in resources(cx, &["aws_security_group"]) {
        for ingress in group.blocks("ingress") {
            let mut cidrs = ingress.value("cidr_blocks").strings();
            cidrs.extend(ingress.value("ipv6_cidr_blocks").strings());
            add(ingress, format!("`{kind}.{name}`"), cidrs);
        }
    }
    for (rule, kind, name) in resources(cx, &["aws_security_group_rule"]) {
        if rule.value("type").as_str() == Some("ingress") {
            let mut cidrs = rule.value("cidr_blocks").strings();
            cidrs.extend(rule.value("ipv6_cidr_blocks").strings());
            add(rule, format!("`{kind}.{name}`"), cidrs);
        }
    }
    for (rule, kind, name) in resources(cx, &["aws_vpc_security_group_ingress_rule"]) {
        let mut cidrs = rule.value("cidr_ipv4").strings();
        cidrs.extend(rule.value("cidr_ipv6").strings());
        add(rule, format!("`{kind}.{name}`"), cidrs);
    }
    out
}

fn report_admin(cx: &mut Context<'_>, openings: Vec<Opening>) {
    let found = openings
        .into_iter()
        .filter(|o| !(o.low == 0 && o.high >= 65535))
        .filter_map(|o| {
            let (port, service) = admin_port(o.low, o.high)?;
            Some((o.at, format!("{} lets any address reach port {port} ({service})", o.what)))
        })
        .collect();
    report_all(cx, found);
}

fn report_all_ports(cx: &mut Context<'_>, openings: Vec<Opening>) {
    let found = openings
        .into_iter()
        .filter(|o| o.low == 0 && o.high >= 65535)
        .map(|o| (o.at, format!("{} lets any address reach every port", o.what)))
        .collect();
    report_all(cx, found);
}

rule!(
    AwsOpenAdminPort,
    "aws-open-admin-port",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-284"],
    "A security group lets any address reach an administration or database port",
    |cx| {
        let openings = aws_openings(cx);
        report_admin(cx, openings);
    }
);

rule!(
    AwsOpenAllPorts,
    "aws-open-all-ports",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-284"],
    "A security group lets any address reach every port",
    |cx| {
        let openings = aws_openings(cx);
        report_all_ports(cx, openings);
    }
);

/// A port list entry of Google Cloud or Azure: `22`, `20-30` or `*`.
fn port_range(text: &str) -> Option<(u32, u32)> {
    if text == "*" {
        return Some((0, 65535));
    }
    match text.split_once('-') {
        Some((low, high)) => Some((low.trim().parse().ok()?, high.trim().parse().ok()?)),
        None => text.trim().parse().ok().map(|p| (p, p)),
    }
}

fn gcp_openings(cx: &Context<'_>) -> Vec<Opening> {
    let mut out = Vec::new();
    for (firewall, kind, name) in resources(cx, &["google_compute_firewall"]) {
        let direction = firewall.value("direction");
        if direction.as_str().is_some_and(|d| d != "INGRESS")
            || !open_to_all(&firewall.value("source_ranges").strings())
        {
            continue;
        }
        for allow in firewall.blocks("allow") {
            let protocol = allow.value("protocol").as_str().unwrap_or_default().to_owned();
            let ports = allow.value("ports");
            let what = format!("`{kind}.{name}`");
            if protocol == "all"
                || (matches!(ports, Value::Missing) && matches!(protocol.as_str(), "tcp" | "udp"))
            {
                out.push(Opening { at: allow.syntax().id(), what, low: 0, high: 65535 });
                continue;
            }
            for (low, high) in ports.strings().iter().filter_map(|p| port_range(p)) {
                out.push(Opening { at: allow.syntax().id(), what: what.clone(), low, high });
            }
        }
    }
    out
}

rule!(
    GcpOpenAdminPort,
    "gcp-open-admin-port",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-284"],
    "A firewall rule lets any address reach an administration or database port",
    |cx| {
        let openings = gcp_openings(cx);
        report_admin(cx, openings);
    }
);

rule!(
    GcpOpenAllPorts,
    "gcp-open-all-ports",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-284"],
    "A firewall rule lets any address reach every port",
    |cx| {
        let openings = gcp_openings(cx);
        report_all_ports(cx, openings);
    }
);

fn azure_openings(cx: &Context<'_>) -> Vec<Opening> {
    let mut rules: Vec<(Block<'_>, String)> = resources(cx, &["azurerm_network_security_rule"])
        .into_iter()
        .map(|(b, k, n)| (b, format!("`{k}.{n}`")))
        .collect();
    for (group, kind, name) in resources(cx, &["azurerm_network_security_group"]) {
        rules.extend(group.blocks("security_rule").map(|b| (b, format!("`{kind}.{name}`"))));
    }
    let mut out = Vec::new();
    for (rule, what) in rules {
        let inbound = rule.value("direction").as_str().is_some_and(|d| d.eq_ignore_ascii_case("Inbound"));
        let allow = rule.value("access").as_str().is_some_and(|a| a.eq_ignore_ascii_case("Allow"));
        let mut sources = rule.value("source_address_prefix").strings();
        sources.extend(rule.value("source_address_prefixes").strings());
        if !inbound || !allow || !open_to_all(&sources) {
            continue;
        }
        let mut ports = rule.value("destination_port_range").strings();
        ports.extend(rule.value("destination_port_ranges").strings());
        for (low, high) in ports.iter().filter_map(|p| port_range(p)) {
            out.push(Opening { at: rule.syntax().id(), what: what.clone(), low, high });
        }
    }
    out
}

rule!(
    AzureOpenAdminPort,
    "azure-open-admin-port",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-284"],
    "A network security rule lets any address reach an administration or database port",
    |cx| {
        let openings = azure_openings(cx);
        report_admin(cx, openings);
    }
);

rule!(
    AzureOpenAllPorts,
    "azure-open-all-ports",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-284"],
    "A network security rule lets any address reach every port",
    |cx| {
        let openings = azure_openings(cx);
        report_all_ports(cx, openings);
    }
);

rule!(
    AzureDatabaseFirewallOpen,
    "azure-database-firewall-open",
    Tier::Recommended,
    Level::Warning,
    &["security", "cwe-284"],
    "A database firewall rule allows every IPv4 address",
    |cx| {
        let types = [
            "azurerm_sql_firewall_rule",
            "azurerm_mssql_firewall_rule",
            "azurerm_postgresql_firewall_rule",
            "azurerm_mysql_firewall_rule",
            "azurerm_mariadb_firewall_rule",
            "azurerm_postgresql_flexible_server_firewall_rule",
            "azurerm_mysql_flexible_server_firewall_rule",
        ];
        let found = resources(cx, &types)
            .into_iter()
            .filter(|(rule, _, _)| {
                rule.value("start_ip_address").as_str() == Some("0.0.0.0")
                    && rule.value("end_ip_address").as_str() == Some("255.255.255.255")
            })
            .map(|(rule, kind, name)| {
                (
                    rule.syntax().id(),
                    format!("`{kind}.{name}` lets every IPv4 address connect to the database"),
                )
            })
            .collect();
        report_all(cx, found);
    }
);
