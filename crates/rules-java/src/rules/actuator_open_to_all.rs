use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_LITERAL, FIELD_ACCESS, METHOD_CALL, NAME_REF};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::string_value;
use crate::syntax::{Call, unparen};

/// Spring Boot's actuator endpoints such as `env`, `heapdump`, `threaddump`, `loggers` or
/// `shutdown` reveal configuration values, the contents of memory and the inner workings of
/// the application, and some of them change its state. A security rule that lets every
/// request reach them with `permitAll()` hands all of that to anyone who can reach the
/// server; a heap dump alone holds the keys and tokens in memory.
///
/// Reported is `permitAll()` on request matchers that cover every actuator endpoint, as
/// `EndpointRequest.toAnyEndpoint()` without `excluding` or the pattern `/actuator/**`, or
/// that name one of the endpoints that expose or change internals. Endpoints meant to be
/// public, such as `health`, `info` and `prometheus`, are left alone.
pub(crate) struct ActuatorOpenToAll(RuleInfo);

impl ActuatorOpenToAll {
    pub(crate) fn new() -> Self {
        Self(info(
            "actuator-open-to-all",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-306"],
            "a Spring security rule lets every request reach all actuator endpoints, or ones that expose memory, configuration or shutdown",
        ))
    }
}

impl Default for ActuatorOpenToAll {
    fn default() -> Self {
        Self::new()
    }
}

/// The matcher methods of the security configurations whose arguments name paths.
const MATCHERS: [&str; 7] = [
    "requestMatchers",
    "antMatchers",
    "mvcMatchers",
    "regexMatchers",
    "pathMatchers",
    "securityMatcher",
    "matchers",
];

/// The actuator endpoints that reveal internals or change the application.
const SENSITIVE: [&str; 22] = [
    "env",
    "heapdump",
    "threaddump",
    "shutdown",
    "jolokia",
    "loggers",
    "configprops",
    "beans",
    "mappings",
    "logfile",
    "httptrace",
    "httpexchanges",
    "sessions",
    "caches",
    "conditions",
    "scheduledtasks",
    "auditevents",
    "flyway",
    "liquibase",
    "quartz",
    "gateway",
    "startup",
];

/// The endpoint classes of the sensitive endpoints, for `EndpointRequest.to(...)`.
const SENSITIVE_CLASSES: [&str; 10] = [
    "EnvironmentEndpoint",
    "HeapDumpWebEndpoint",
    "ThreadDumpEndpoint",
    "ShutdownEndpoint",
    "LoggersEndpoint",
    "ConfigurationPropertiesReportEndpoint",
    "BeansEndpoint",
    "MappingsEndpoint",
    "LogFileWebEndpoint",
    "HttpExchangesEndpoint",
];

impl Rule for ActuatorOpenToAll {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL]).tokens(&["permitAll"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "org.springframework") {
            return;
        }
        let mut found = Vec::new();
        for node in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(node) else { continue };
            if !call.named("permitAll") || call.arg_count() != 0 {
                continue;
            }
            let Some(matcher) = call.receiver.map(unparen).and_then(Call::of) else { continue };
            if !MATCHERS.iter().any(|m| matcher.named(m)) {
                continue;
            }
            if let Some((arg, what)) = matcher.arguments().find_map(|a| exposes(a).map(|w| (a, w))) {
                found.push((arg, what));
            }
        }
        for (arg, what) in found {
            cx.report(arg, format!("every request may reach {what} without logging in"))
                .note("actuator endpoints such as `env` and `heapdump` reveal configuration and memory; require a role for them")
                .emit();
        }
    }
}

/// What a matcher argument opens that should not be open, described for the message.
fn exposes(arg: SyntaxNode<'_>) -> Option<String> {
    let arg = unparen(arg);
    if let Some(path) = string_value(arg) {
        return sensitive_path(&path);
    }
    let call = Call::of(arg)?;
    if call.named("toAnyEndpoint") && call.arg_count() == 0 && on_endpoint_request(call) {
        return Some("every actuator endpoint".to_owned());
    }
    if call.named("to") && on_endpoint_request(call) {
        return call.arguments().map(unparen).find_map(|a| {
            if let Some(name) = string_value(a) {
                return SENSITIVE.contains(&name.as_str()).then(|| format!("the actuator endpoint `{name}`"));
            }
            let class = (a.kind() == CLASS_LITERAL).then(|| a.first_child()).flatten()?;
            let simple = class.last_token()?;
            let simple = std::str::from_utf8(simple.text()).ok()?;
            SENSITIVE_CLASSES.contains(&simple).then(|| format!("the actuator endpoint `{simple}`"))
        });
    }
    None
}

/// Whether the receiver of a call is the class `EndpointRequest`.
fn on_endpoint_request(call: Call<'_>) -> bool {
    call.receiver.map(unparen).is_some_and(|r| {
        (r.kind() == NAME_REF || r.kind() == FIELD_ACCESS)
            && r.last_token().is_some_and(|t| t.text() == b"EndpointRequest")
    })
}

/// What a path pattern opens, if it covers every actuator endpoint or a sensitive one.
fn sensitive_path(path: &str) -> Option<String> {
    let rest = path.strip_prefix("/actuator")?;
    if rest.starts_with('*') || rest.starts_with("/*") {
        return Some(format!("every actuator endpoint (`{path}`)"));
    }
    let rest = rest.strip_prefix('/')?;
    let name = rest.split('/').next()?;
    let tail = &rest[name.len()..];
    let whole = tail.is_empty() || tail.starts_with("/*") || tail == "/";
    (whole && SENSITIVE.contains(&name)).then(|| format!("the actuator endpoint `{name}`"))
}
