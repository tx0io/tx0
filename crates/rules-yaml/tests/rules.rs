//! One annotated example per rule.

mod common;

use common::example;

const K: &str = "deploy/app.yaml";
const W: &str = ".github/workflows/ci.yml";
const C: &str = "compose.yaml";
const A: &str = "action.yml";

/// A Deployment whose container has the given lines, indented under the container.
fn deployment(container: &str, pod: &str) -> String {
    let indent = |text: &str, by: &str| text.lines().fold(String::new(), |out, line| out + by + line + "\n");
    let container = indent(container, "          ");
    let pod = indent(pod, "      ");
    format!(
        "apiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: web\nspec:\n  selector:\n    matchLabels:\n      app: web\n  template:\n    metadata:\n      labels:\n        app: web\n    spec:\n{pod}      containers:\n        - name: web\n          image: nginx:1.27\n{container}"
    )
}

#[test]
fn yaml() {
    example(
        "yaml:duplicate-key",
        K,
        "a: 1\nb:\n  c: 2\n  c: 3 # want \"`c` is a key of this mapping already\"\nd: {x: 1, y: 2}\n",
    );
    // Template syntax in a comment, as in the examples of a values.yaml, is a comment.
    example(
        "yaml:duplicate-key",
        "charts/a/values.yaml",
        "replicaCount: 1\n# name: {{ .Release.Name }}\nimage: a\nreplicaCount: 3 # want \"`replicaCount` is a key\"\n",
    );
    // A template is YAML only once it is rendered, and its conditions repeat keys.
    example(
        "yaml:duplicate-key",
        "charts/a/templates/cm.yaml",
        "{{- if .Values.a }}\nkey: 1\n{{- else }}\nkey: 2\n{{- end }}\n",
    );
}

#[test]
fn template_text_in_strings_and_block_scalars_is_text() {
    let quoted = deployment("securityContext:\n  privileged: true # want \"is privileged\"", "").replacen(
        "name: web",
        "name: \"{{ .Release.Name }}\"",
        1,
    );
    example("kubernetes:privileged-container", K, &quoted);
    let alert = format!(
        "{}---\napiVersion: v1\nkind: ConfigMap\nmetadata:\n  name: alerts\ndata:\n  title.tmpl: |\n    {{{{ .CommonLabels.alertname }}}} on {{{{ .CommonLabels.instance }}}}\n",
        deployment("securityContext:\n  privileged: true # want \"is privileged\"", "")
    );
    example("kubernetes:privileged-container", K, &alert);
    // An expression outside a string is template syntax: the file is not checked.
    let helm = deployment("securityContext:\n  privileged: true", "").replacen(
        "name: web",
        "name: {{ .Release.Name }}",
        1,
    );
    example("kubernetes:privileged-container", K, &helm);
}

#[test]
fn kubernetes_privileges() {
    example(
        "kubernetes:privileged-container",
        K,
        &deployment("securityContext:\n  privileged: true # want \"is privileged\"", ""),
    );
    example(
        "kubernetes:privilege-escalation-allowed",
        K,
        &deployment("securityContext:\n  allowPrivilegeEscalation: true # want \"setuid\"", ""),
    );
    example(
        "kubernetes:privilege-escalation-not-blocked",
        K,
        &deployment("securityContext:\n  allowPrivilegeEscalation: false", ""),
    );
    example(
        "kubernetes:dangerous-capability",
        K,
        &deployment(
            "securityContext:\n  capabilities:\n    add: [NET_BIND_SERVICE, SYS_ADMIN] # want \"adds `SYS_ADMIN`\"",
            "",
        ),
    );
    example(
        "kubernetes:capabilities-not-dropped",
        K,
        &deployment("securityContext:\n  capabilities:\n    drop: [ALL]", ""),
    );
    example(
        "kubernetes:runs-as-root",
        K,
        &deployment("securityContext:\n  runAsUser: 0 # want \"runs as user 0\"", ""),
    );
    example("kubernetes:run-as-non-root-unset", K, &deployment("", "securityContext:\n  runAsNonRoot: true"));
    example(
        "kubernetes:writable-root-filesystem",
        K,
        &deployment("securityContext:\n  readOnlyRootFilesystem: true", ""),
    );
    example(
        "kubernetes:proc-mount-unmasked",
        K,
        &deployment("securityContext:\n  procMount: Unmasked # want \"masked by default\"", ""),
    );
    example(
        "kubernetes:seccomp-unconfined",
        K,
        &deployment(
            "securityContext:\n  seccompProfile:\n    type: Unconfined # want \"any system call\"",
            "",
        ),
    );
    example(
        "kubernetes:apparmor-unconfined",
        K,
        &deployment(
            "securityContext:\n  appArmorProfile:\n    type: Unconfined # want \"AppArmor does not confine\"",
            "",
        ),
    );
    example(
        "kubernetes:host-process-container",
        K,
        &deployment(
            "securityContext:\n  windowsOptions:\n    hostProcess: true # want \"directly on the Windows node\"",
            "",
        ),
    );
}

#[test]
fn kubernetes_host_access() {
    example("kubernetes:host-network", K, &deployment("", "hostNetwork: true # want \"network namespace\""));
    example("kubernetes:host-pid", K, &deployment("", "hostPID: true # want \"process namespace\""));
    example("kubernetes:host-ipc", K, &deployment("", "hostIPC: true # want \"IPC namespace\""));
    example(
        "kubernetes:host-port",
        K,
        &deployment("ports:\n  - containerPort: 80\n    hostPort: 8080 # want \"port 8080 of the node\"", ""),
    );
    example(
        "kubernetes:host-path-volume",
        K,
        &deployment(
            "",
            "volumes:\n  - name: logs\n    hostPath: # want \"mounts `/var/log`\"\n      path: /var/log\n  - name: tmp\n    emptyDir: {}",
        ),
    );
    example(
        "kubernetes:container-runtime-socket",
        K,
        &deployment(
            "",
            "volumes:\n  - name: sock\n    hostPath: # want \"control of every container\"\n      path: /var/run/docker.sock",
        ),
    );
    example(
        "kubernetes:unsafe-sysctl",
        K,
        &deployment(
            "",
            "securityContext:\n  sysctls:\n    - name: net.ipv4.tcp_syncookies\n      value: \"1\"\n    - name: kernel.msgmax # want \"not a namespaced, safe sysctl\"\n      value: \"65536\"",
        ),
    );
    example(
        "kubernetes:shared-process-namespace",
        K,
        &deployment("", "shareProcessNamespace: true # want \"sees the processes\""),
    );
    example(
        "kubernetes:service-account-token-mounted",
        K,
        "apiVersion: v1\nkind: Pod # want \"API token mounted\"\nspec:\n  containers:\n    - name: a\n      image: a:1\n",
    );
}

#[test]
fn kubernetes_configuration() {
    example(
        "kubernetes:missing-resource-limits",
        K,
        &deployment("resources:\n  limits:\n    memory: 128Mi", ""),
    );
    example(
        "kubernetes:missing-resource-requests",
        K,
        &deployment("resources:\n  requests:\n    cpu: 100m", ""),
    );
    example(
        "kubernetes:image-latest-tag",
        K,
        "apiVersion: v1\nkind: Pod\nspec:\n  containers:\n    - name: a\n      image: nginx:latest # want \"different image at each pull\"\n    - name: b\n      image: busybox # want \"different image\"\n    - name: c\n      image: redis:7@sha256:00\n",
    );
    example(
        "kubernetes:secret-in-env",
        K,
        &deployment(
            "env:\n  - name: DB_PASSWORD\n    value: Tr0ub4dor3 # want \"`DB_PASSWORD` holds a credential\"\n  - name: API_TOKEN\n    valueFrom:\n      secretKeyRef: {name: s, key: k}\n  - name: LOG_LEVEL\n    value: debug",
            "",
        ),
    );
    example(
        "kubernetes:default-namespace",
        K,
        "apiVersion: v1\nkind: ConfigMap\nmetadata:\n  name: c\n  namespace: default # want \"share it with everything\"\n",
    );
    example(
        "kubernetes:node-port-service",
        K,
        "apiVersion: v1\nkind: Service\nspec:\n  type: NodePort # want \"every node\"\n  ports: [{port: 80}]\n",
    );
    example(
        "kubernetes:missing-liveness-probe",
        K,
        &deployment("livenessProbe:\n  httpGet: {path: /, port: 80}", ""),
    );
    example(
        "kubernetes:missing-readiness-probe",
        K,
        &deployment("readinessProbe:\n  httpGet: {path: /, port: 80}", ""),
    );
    example(
        "kubernetes:ingress-without-tls",
        K,
        "apiVersion: networking.k8s.io/v1\nkind: Ingress # want \"plain HTTP\"\nspec:\n  rules:\n    - host: example.org\n",
    );
}

#[test]
fn kubernetes_rbac() {
    let role = |rules: &str| {
        format!(
            "apiVersion: rbac.authorization.k8s.io/v1\nkind: ClusterRole\nmetadata:\n  name: r\nrules:\n{rules}"
        )
    };
    example(
        "kubernetes:rbac-wildcard",
        K,
        &role("  - apiGroups: [\"\"] # want \"every verb\"\n    resources: [pods]\n    verbs: [\"*\"]\n"),
    );
    example(
        "kubernetes:rbac-reads-secrets",
        K,
        &role(
            "  - apiGroups: [\"\"] # want \"read every Secret\"\n    resources: [secrets]\n    verbs: [get, list]\n  - resources: [secrets]\n    resourceNames: [one]\n    verbs: [get]\n",
        ),
    );
    example(
        "kubernetes:rbac-escalation",
        K,
        &role(
            "  - apiGroups: [rbac.authorization.k8s.io] # want \"`bind` lets\"\n    resources: [clusterroles]\n    verbs: [bind]\n",
        ),
    );
    example(
        "kubernetes:cluster-admin-binding",
        K,
        "apiVersion: rbac.authorization.k8s.io/v1\nkind: ClusterRoleBinding\nroleRef:\n  kind: ClusterRole\n  name: cluster-admin # want \"every right\"\n",
    );
}

#[test]
fn kubernetes_bugs() {
    example(
        "kubernetes:duplicate-env-name",
        K,
        &deployment(
            "env:\n  - name: MODE\n    value: a\n  - name: MODE # want \"`MODE` is set twice\"\n    value: b",
            "",
        ),
    );
    example(
        "kubernetes:duplicate-container-name",
        K,
        "apiVersion: v1\nkind: Pod\nspec:\n  containers:\n    - name: a\n      image: a:1\n    - name: a # want \"another container of the pod is named `a`\"\n      image: b:1\n",
    );
    example(
        "kubernetes:duplicate-container-port",
        K,
        &deployment(
            "ports:\n  - containerPort: 80\n  - containerPort: 80 # want \"listed twice\"\n  - containerPort: 80\n    protocol: UDP",
            "",
        ),
    );
    example(
        "kubernetes:selector-mismatch",
        K,
        "apiVersion: apps/v1\nkind: Deployment\nspec:\n  selector:\n    matchLabels:\n      app: web # want \"selects none of its pods\"\n  template:\n    metadata:\n      labels:\n        app: api\n    spec:\n      containers: [{name: a, image: a:1}]\n",
    );
    example(
        "kubernetes:invalid-port",
        K,
        &deployment("ports:\n  - containerPort: 70000 # want \"not a valid port\"", ""),
    );
    example(
        "kubernetes:removed-api-version",
        K,
        "apiVersion: extensions/v1beta1 # want \"removed in Kubernetes 1.22\"\nkind: Ingress\nspec: {}\n---\napiVersion: batch/v1beta1\nkind: Job\n",
    );
    example(
        "kubernetes:unknown-volume-mount",
        K,
        &deployment(
            "volumeMounts:\n  - name: data\n    mountPath: /data\n  - name: cache # want \"not a volume of the pod\"\n    mountPath: /cache",
            "volumes:\n  - name: data\n    emptyDir: {}",
        ),
    );
}

#[test]
fn actions_supply_chain() {
    example(
        "actions:unpinned-action",
        W,
        "on: push\njobs:\n  a:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - uses: someone/tool@v1 # want \"pin the full commit SHA\"\n      - uses: someone/tool@0123456789abcdef0123456789abcdef01234567\n      - uses: ./local\n",
    );
    example(
        "actions:action-on-branch",
        W,
        "on: push\njobs:\n  a:\n    steps:\n      - uses: actions/setup-node@main # want \"`main` branch\"\n",
    );
    example(
        "actions:docker-action-floating-tag",
        W,
        "on: push\njobs:\n  a:\n    steps:\n      - uses: docker://alpine # want \"another image\"\n      - uses: docker://alpine:3.20\n",
    );
    example(
        "actions:remote-script-into-shell",
        W,
        "on: push\njobs:\n  a:\n    steps:\n      - run: curl -fsSL https://example.org/i.sh | bash # want \"without any check\"\n      - run: curl -fsSL https://example.org/x -o x\n",
    );
    example(
        "actions:secrets-inherit",
        W,
        "on: push\njobs:\n  a:\n    uses: org/repo/.github/workflows/x.yml@0123456789abcdef0123456789abcdef01234567\n    secrets: inherit # want \"hands all secrets\"\n",
    );
}

#[test]
fn actions_injection() {
    example(
        "actions:script-injection",
        W,
        "on: issues\njobs:\n  a:\n    steps:\n      - run: echo \"${{ github.event.issue.title }}\" # want \"`github.event.issue.title` is pasted\"\n      - run: echo \"$TITLE\"\n        env:\n          TITLE: ${{ github.event.issue.title }}\n      - uses: actions/github-script@v7\n        with:\n          script: console.log(\"${{ github.head_ref }}\") # want \"`github.head_ref`\"\n      - run: echo ${{ github.sha }}\n",
    );
    example(
        "actions:input-injection",
        A,
        "name: x\nruns:\n  using: composite\n  steps:\n    - run: echo ${{ inputs.name }} # want \"`inputs.name` is pasted\"\n      shell: bash\n",
    );
    example(
        "actions:privileged-checkout-of-pull-request",
        W,
        "on: pull_request_target\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4\n        with:\n          ref: ${{ github.event.pull_request.head.sha }} # want \"runs its code\"\n",
    );
    example(
        "actions:secret-printed",
        W,
        "on: push\njobs:\n  a:\n    steps:\n      - run: echo ${{ secrets.TOKEN }} # want \"`secrets.TOKEN` is printed\"\n      - run: echo ${{ secrets.TOKEN }} > token\n",
    );
    example(
        "actions:unsecure-commands-allowed",
        W,
        "on: push\nenv:\n  ACTIONS_ALLOW_UNSECURE_COMMANDS: true # want \"set environment variables\"\njobs: {}\n",
    );
}

#[test]
fn actions_permissions() {
    example(
        "actions:write-all-permissions",
        W,
        "on: push\npermissions: write-all # want \"`write-all`\"\njobs:\n  a:\n    permissions: write-all # want \"job `a`\"\n",
    );
    example(
        "actions:missing-permissions",
        W,
        "on: push\njobs: # want \"no `permissions:`\"\n  a:\n    runs-on: x\n",
    );
    example(
        "actions:self-hosted-runner-on-pull-requests",
        W,
        "on: [pull_request]\njobs:\n  a:\n    runs-on: [self-hosted, linux] # want \"self-hosted machine\"\n",
    );
    example(
        "actions:checkout-persists-credentials",
        W,
        "on: push\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@v4 # want \"`.git/config`\"\n      - uses: actions/checkout@v4\n        with:\n          persist-credentials: false\n",
    );
}

#[test]
fn actions_bugs() {
    example(
        "actions:disabled-workflow-command",
        W,
        "on: push\njobs:\n  a:\n    steps:\n      - run: echo \"::set-env name=A::1\" # want \"no longer works\"\n",
    );
    example(
        "actions:deprecated-workflow-command",
        W,
        "on: push\njobs:\n  a:\n    steps:\n      - run: echo \"::set-output name=a::1\" # want \"deprecated\"\n",
    );
    example(
        "actions:unknown-needs",
        W,
        "on: push\njobs:\n  build:\n    runs-on: x\n  test:\n    needs: [build, lint] # want \"needs `lint`\"\n",
    );
    example(
        "actions:duplicate-step-id",
        W,
        "on: push\njobs:\n  a:\n    steps:\n      - id: x\n      - id: x # want \"used twice\"\n",
    );
    example(
        "actions:continue-on-error",
        W,
        "on: push\njobs:\n  a:\n    continue-on-error: true # want \"goes unnoticed\"\n",
    );
    example(
        "actions:missing-timeout",
        W,
        "on: push\njobs:\n  a: # want \"no `timeout-minutes`\"\n    runs-on: x\n  b:\n    timeout-minutes: 5\n",
    );
    example(
        "actions:condition-always-true",
        W,
        "on: push\njobs:\n  a:\n    if: ${{ github.ref }} == 'refs/heads/main' # want \"always true\"\n    steps:\n      - if: ${{ success() }}\n",
    );
}

#[test]
fn compose() {
    example(
        "compose:privileged-service",
        C,
        "services:\n  a:\n    image: a:1\n    privileged: true # want \"is privileged\"\n",
    );
    example(
        "compose:host-network",
        C,
        "services:\n  a:\n    image: a:1\n    network_mode: host # want \"network namespace\"\n",
    );
    example(
        "compose:host-pid",
        C,
        "services:\n  a:\n    image: a:1\n    pid: host # want \"process namespace\"\n",
    );
    example(
        "compose:host-ipc",
        C,
        "services:\n  a:\n    image: a:1\n    ipc: host # want \"IPC namespace\"\n",
    );
    example(
        "compose:host-user-namespace",
        C,
        "services:\n  a:\n    image: a:1\n    userns_mode: host # want \"user namespace\"\n",
    );
    example(
        "compose:container-runtime-socket",
        C,
        "services:\n  a:\n    image: a:1\n    volumes:\n      - /var/run/docker.sock:/var/run/docker.sock # want \"control of the host\"\n      - ./data:/data\n",
    );
    example(
        "compose:sensitive-host-mount",
        C,
        "services:\n  a:\n    image: a:1\n    volumes:\n      - /etc:/host/etc:ro # want \"mounts `/etc`\"\n      - /srv/data:/data\n",
    );
    example(
        "compose:dangerous-capability",
        C,
        "services:\n  a:\n    image: a:1\n    cap_add: [NET_ADMIN] # want \"adds `NET_ADMIN`\"\n",
    );
    example(
        "compose:image-latest-tag",
        C,
        "services:\n  a:\n    image: redis # want \"different `redis`\"\n  b:\n    image: redis:7\n",
    );
    example(
        "compose:secret-in-environment",
        C,
        "services:\n  a:\n    image: a:1\n    environment:\n      DB_PASSWORD: Tr0ub4dor3 # want \"`DB_PASSWORD` of service `a`\"\n      API_TOKEN: ${API_TOKEN}\n  b:\n    image: b:1\n    environment:\n      - SECRET=q8Zr2LmXv0 # want \"`SECRET` of service `b`\"\n",
    );
    example(
        "compose:security-profile-disabled",
        C,
        "services:\n  a:\n    image: a:1\n    security_opt: [seccomp:unconfined] # want \"seccomp:unconfined\"\n",
    );
    example(
        "compose:database-port-published",
        C,
        "services:\n  db:\n    image: postgres:16\n    ports:\n      - \"5432:5432\" # want \"PostgreSQL port\"\n      - \"127.0.0.1:5433:5432\"\n",
    );
    example(
        "compose:duplicate-host-port",
        C,
        "services:\n  a:\n    image: a:1\n    ports: [\"8080:80\"]\n  b:\n    image: b:1\n    ports:\n      - \"8080:8000\" # want \"published by service `a`\"\n",
    );
    example(
        "compose:unknown-dependency",
        C,
        "services:\n  a:\n    image: a:1\n    depends_on: [db] # want \"depends on `db`\"\n",
    );
    example(
        "compose:obsolete-version",
        C,
        "version: \"3.8\" # want \"obsolete\"\nservices:\n  a:\n    image: a:1\n",
    );
}

#[test]
fn spring() {
    let app = "src/main/resources/application.yml";
    example(
        "spring:actuator-exposes-all",
        app,
        "management:\n  endpoints:\n    web:\n      exposure:\n        include: \"*\" # want \"every actuator endpoint is exposed\"\n",
    );
    example(
        "spring:actuator-exposes-all",
        "config/application-prod.yaml",
        "management.endpoints.web.exposure.include: health,*  # want \"every actuator endpoint is exposed\"\n---\nspring.config.activate.on-profile: dev\nmanagement.endpoints.web.exposure.include: \"*\"\n",
    );
    example(
        "spring:actuator-exposes-all",
        app,
        "management:\n  endpoints.web.exposure:\n    include: \"*\"\n    exclude: heapdump,env,threaddump\n",
    );
    example(
        "spring:actuator-exposes-all",
        "src/main/resources/application-dev.yml",
        "management.endpoints.web.exposure.include: \"*\"\n",
    );
    example(
        "spring:actuator-exposes-all",
        "deploy/values.yml",
        "management.endpoints.web.exposure.include: \"*\"\n",
    );
    example(
        "spring:actuator-exposes-all",
        "spring-boot-admin-samples/client/src/main/resources/application.yml",
        "management.endpoints.web.exposure.include: \"*\"\n",
    );
    example(
        "spring:h2-console-enabled",
        app,
        "spring:\n  h2:\n    console:\n      enabled: true # want \"the H2 web console is switched on\"\n",
    );
    example(
        "spring:h2-console-enabled",
        app,
        "spring:\n  h2.console.enabled: false\n---\nspring:\n  profiles: local\n  h2.console.enabled: true\n",
    );
    example(
        "spring:stack-trace-in-errors",
        app,
        "server:\n  error:\n    include-stacktrace: always # want \"every error response carries the stack trace\"\n",
    );
    example(
        "spring:stack-trace-in-errors",
        "bootstrap.yml",
        "server.error.includeStacktrace: ALWAYS # want \"every error response carries the stack trace\"\nserver.error.include-message: always\n",
    );
    example("spring:stack-trace-in-errors", app, "server.error.include-stacktrace: on_param\n");
}
