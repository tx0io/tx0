//! One annotated example per rule.

mod common;

use common::example;

#[test]
fn base_images() {
    example(
        "base-image-latest",
        "FROM golang:1.22 AS build\n# want \"follows the `latest` tag\"\nFROM alpine:latest\nCOPY --from=build /a /a\n",
    );
    example(
        "base-image-untagged",
        "ARG BASE=python:3.12\nFROM $BASE AS a\n# want \"has no tag\"\nFROM ubuntu\nFROM scratch\nFROM a\n",
    );
    example(
        "base-image-without-digest",
        "# want \"named by a tag\"\nFROM node:20-alpine AS build\nFROM node:20-alpine@sha256:0123 AS run\n",
    );
    example(
        "fixed-platform",
        "# want \"always builds for `linux/amd64`\"\nFROM --platform=linux/amd64 debian:12\nFROM --platform=$BUILDPLATFORM debian:12\n",
    );
}

#[test]
fn users_and_permissions() {
    example("last-user-root", "FROM debian:12\nUSER app\nRUN id\n# want \"runs as root\"\nUSER root\n");
    example("last-user-root", "FROM debian:12\nUSER root\nRUN apt-get update\nUSER 1000\n");
    example(
        "no-user",
        "FROM debian:12 AS build\nUSER app\n# want \"sets no USER\"\nFROM debian:12\nCMD [\"x\"]\n",
    );
    example(
        "world-writable-permissions",
        "FROM debian:12\n# want \"`chmod 777`\"\nRUN chmod -R 777 /data\nRUN chmod 755 /app && chmod o-w /x\n",
    );
    example(
        "sudo-in-run",
        "FROM debian:12\n# want \"`sudo` in a build step\"\nRUN sudo apt-get install -y curl\n",
    );
    example("ssh-port-exposed", "FROM debian:12\n# want \"port 22\"\nEXPOSE 22\nEXPOSE 2222 8080\n");
}

#[test]
fn downloads() {
    example(
        "remote-script-into-shell",
        "FROM debian:12\n# want \"piped into `bash`\"\nRUN curl -fsSL https://example.org/install.sh | bash\nRUN curl -fsSL https://example.org/key | gpg --dearmor -o /k\n",
    );
    example(
        "add-from-url",
        "FROM debian:12\n# want \"fetches this URL\"\nADD https://example.org/tool.tar.gz /opt/\nADD --checksum=sha256:00 https://example.org/t.tgz /opt/\nADD local.tgz /opt/\n",
    );
    example(
        "tls-verification-off",
        "FROM debian:12\n# want \"`curl --insecure`\"\nRUN curl -k https://example.org/x -o /x\n# want \"`NODE_TLS_REJECT_UNAUTHORIZED=0`\"\nENV NODE_TLS_REJECT_UNAUTHORIZED=0\nRUN curl -fsSL https://example.org/x\n",
    );
    example(
        "package-signature-check-off",
        "FROM debian:12\n# want \"apt without authentication\"\nRUN apt-get install -y --allow-unauthenticated curl\n# want \"`apk --allow-untrusted`\"\nRUN apk add --allow-untrusted /tmp/x.apk\n",
    );
}

#[test]
fn secrets_in_variables() {
    example(
        "secret-in-build-variable",
        "FROM debian:12\n# want \"ENV `DB_PASSWORD` holds a credential\"\nENV DB_PASSWORD=Tr0ub4dor3\n# want \"ARG `NPM_TOKEN`\"\nARG NPM_TOKEN=npm_0123456789\nARG GITHUB_TOKEN\nENV API_KEY=$API_KEY PASSWORD_FILE=/run/secrets/db\n",
    );
}

#[test]
fn package_managers() {
    example(
        "apt-install-without-yes",
        "FROM debian:12\n# want \"asks for confirmation\"\nRUN apt-get update && apt-get install curl\nRUN apt-get install -y curl && apt-get install -qq git && apt-get -yq install make\n",
    );
    example(
        "yum-install-without-yes",
        "FROM fedora:40\n# want \"`dnf` asks for confirmation\"\nRUN dnf install git\nRUN dnf install -y git && yum -y install make && zypper -n install vim\n# want \"`zypper` asks\"\nRUN zypper install vim\n",
    );
    example(
        "apt-update-in-own-step",
        "FROM debian:12\n# want \"cached on its own\"\nRUN apt-get update\nRUN apt-get install -y curl\nRUN apt-get update && apt-get install -y git\n",
    );
    example(
        "apt-lists-kept",
        "FROM debian:12\n# want \"package lists stay\"\nRUN apt-get update && apt-get install -y curl\nRUN apt-get update && apt-get install -y git && rm -rf /var/lib/apt/lists/*\nRUN --mount=type=cache,target=/var/lib/apt apt-get update && apt-get install -y make\n",
    );
    example(
        "apt-installs-recommends",
        "FROM debian:12\n# want \"recommended packages\"\nRUN apt-get install -y curl\nRUN apt-get install -y --no-install-recommends git\n",
    );
    example(
        "apt-version-unpinned",
        "FROM debian:12\n# want \"is installed in whatever version\"\nRUN apt-get install -y curl=7.88.1-10\\\n    git\nRUN apt-get install -y make=4.3-4.1\n",
    );
    example(
        "apt-upgrade",
        "FROM debian:12\n# want \"upgrading every package\"\nRUN apt-get update && apt-get -y upgrade\n",
    );
    example(
        "apk-cache-kept",
        "FROM alpine:3.20\n# want \"apk index stays\"\nRUN apk add curl\nRUN apk add --no-cache git\nRUN apk add make && rm -rf /var/cache/apk/*\n",
    );
    example(
        "dnf-cache-kept",
        "FROM fedora:40\n# want \"package cache stays\"\nRUN dnf install -y git\nRUN dnf install -y make && dnf clean all\n",
    );
    example(
        "pip-cache-kept",
        "FROM python:3.12\n# want \"pip's cache\"\nRUN pip install -r requirements.txt\nRUN pip install --no-cache-dir -r requirements.txt\n",
    );
    example(
        "pip-version-unpinned",
        "FROM python:3.12\n# want \"`requests` is installed\"\nRUN pip install --no-cache-dir requests\nRUN pip install flask==3.0.0 && pip install -r requirements.txt && pip install .\n",
    );
    example(
        "npm-install-in-build",
        "FROM node:20\n# want \"`npm install` may change\"\nRUN npm install\nRUN npm ci && npm install -g pnpm\n",
    );
}

#[test]
fn instructions_that_do_not_take_effect() {
    example(
        "repeated-cmd",
        "FROM debian:12\n# want \"this CMD has no effect\"\nCMD [\"a\"]\nCMD [\"b\"]\nFROM debian:12\nCMD [\"c\"]\n",
    );
    example(
        "repeated-entrypoint",
        "FROM debian:12\n# want \"this ENTRYPOINT has no effect\"\nENTRYPOINT [\"a\"]\nENTRYPOINT [\"b\"]\n",
    );
    example(
        "repeated-healthcheck",
        "FROM debian:12\n# want \"this HEALTHCHECK has no effect\"\nHEALTHCHECK CMD [\"a\"]\nHEALTHCHECK NONE\n",
    );
    example(
        "copy-from-unknown-stage",
        "FROM golang:1.22 AS build\nFROM debian:12\nCOPY --from=build /a /a\n# want \"stage `bulid` is not defined\"\nCOPY --from=bulid /b /b\nCOPY --from=nginx:latest /c /c\nCOPY --from=0 /d /d\nCOPY --from=busybox /bin/busybox /bin/\nCOPY --from=rust /usr/local/cargo /cargo\n",
    );
    example(
        "duplicate-stage-name",
        "FROM a:1 AS build\n# want \"a stage named `build` exists already\"\nFROM b:1 AS build\n",
    );
    example(
        "invalid-exposed-port",
        "FROM debian:12\n# want \"`70000` is not a port\"\nEXPOSE 80 70000\nEXPOSE 53/udp $PORT\n",
    );
    example(
        "copy-sources-to-file",
        "FROM debian:12\n# want \"needs a directory\"\nCOPY a.txt b.txt /app\nCOPY a.txt b.txt /app/\nCOPY [\"a\", \"b\", \"/dst/\"]\nCOPY a /dst\n",
    );
    example(
        "global-arg-not-redeclared",
        "ARG VERSION=1.2\nFROM debian:12\n# want \"`VERSION` is declared before FROM only\"\nRUN echo $VERSION\nFROM debian:12\nARG VERSION\nRUN echo ${VERSION}\n",
    );
    example("unknown-instruction", "FROM debian:12\n# want \"`COPPY` is not an instruction\"\nCOPPY a /b\n");
    // A line that ends in two escape characters still continues, as in Docker.
    example(
        "unknown-instruction",
        "FROM debian:12\nRUN for f in a b; do \\\\\n      echo $f ; \\\\\n    done\n# want \"`COPPY` is not an instruction\"\nCOPPY a /b\n",
    );
    // A template of a Dockerfile, which a build tool renders first.
    example(
        "unknown-instruction",
        "<% if (base == 'ubi') { %>\nFROM ${base_image}\n<% } %>\nRUN <%= retry.loop(\"apk\", \"apk add wget\") %>\n",
    );
    example(
        "path-replaced",
        "FROM debian:12\n# want \"PATH is replaced\"\nENV PATH=/opt/bin\nENV PATH=/opt/bin:$PATH\n",
    );
}

#[test]
fn forms_with_drawbacks() {
    example(
        "relative-workdir",
        "FROM debian:12\n# want \"relative to whatever directory\"\nWORKDIR app\nWORKDIR /srv\nWORKDIR data\n",
    );
    example(
        "shell-form-entrypoint",
        "FROM debian:12\n# want \"in shell form the shell is process 1\"\nENTRYPOINT /app/run --flag\n",
    );
    example("shell-form-cmd", "FROM debian:12\n# want \"in shell form the shell\"\nCMD /app/run --flag\n");
    example(
        "maintainer-instruction",
        "FROM debian:12\n# want \"MAINTAINER is deprecated\"\nMAINTAINER someone\n",
    );
    example(
        "cd-in-run",
        "FROM debian:12\n# want \"`cd` lasts only\"\nRUN cd /src && make\nRUN make -C /src\n",
    );
    example(
        "missing-healthcheck",
        "FROM debian:12 AS build\n# want \"defines no HEALTHCHECK\"\nFROM debian:12\nCMD [\"x\"]\n",
    );
    example(
        "pipe-without-pipefail",
        "FROM debian:12\n# want \"the step succeeds\"\nRUN curl -fsSL https://x | tar -xz\nRUN set -o pipefail && curl -fsSL https://x | tar -xz\n",
    );
}
